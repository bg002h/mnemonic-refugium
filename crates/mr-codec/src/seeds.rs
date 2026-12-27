//! Seeds: ms1 plates, typed words, seed letters, passphrases and the merge
//! (spec §1a "ms1 is not BIP 93's `ms`", "Passphrases"; §5c "Seed letter",
//! "Other wordlists", "Which language typed words are in", "Making a lettered
//! seed", "Recovery from seeds"; plan M10a, D8).
//!
//! **Secrets.** A [`Seed`] holds its entropy, its passphrase and its 64-byte
//! BIP-39 seed in [`Zeroizing`] buffers, scrubbed on drop. Its `Debug` prints
//! only what the card or a kit note may show (input positions, letter,
//! language, word count, master fingerprint). No error text carries a word,
//! a passphrase or entropy: an input is named by its position `n` in
//! `--seeds` (from 1). Two things are printed on purpose, as the spec pins:
//! the expanded words of a typed seed ("seed \<n\> read as \<language\>: \<words\>",
//! so they can be checked against the backup) and a seed's word 1 beside its
//! letter; both come back as print lines, never inside an [`Error`]. Where a
//! crate type cannot be scrubbed (`bitcoin::bip32::Xpriv` holds a
//! `SecretKey`, and a `[u8; 64]` seed passes through the stack), it lives
//! only inside one function call; an `Xpriv` is erased with
//! `non_secure_erase` before it is dropped, and bip39's `Mnemonic` is built
//! with its `zeroize` feature.
//!
//! **Word matcher** (spec §5c, *default*; plan §1). `mr` builds its own index
//! per list rather than calling bip39's `parse` (which refuses a sentence
//! valid in two lists) or `words_by_prefix` (which misses matches in the
//! unsorted lists): each typed word is NFKD-normalised; in the six
//! Latin-script lists it also matches a list word equal to it after
//! stripping combining marks and lower-casing, or, when it has exactly four
//! letters, the list word whose first four letters so stripped equal it; in
//! the Japanese, Korean and Chinese lists it matches only a list word it
//! equals. The words are accepted in the lists where every word matches and
//! the checksum holds, and the sentence is rebuilt from the canonical list
//! words.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpriv, Xpub};
use bitcoin::hashes::{Hash, sha256};
use bitcoin::secp256k1::{All, Secp256k1};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use zeroize::{Zeroize, Zeroizing};

use crate::header::{ChildLength, letter_char};
use crate::{Error, Network};

/// The most seeds one run takes, after merging (spec §5c: "The tool refuses
/// more than 16 seeds (after merging)").
pub const MAX_SEEDS: usize = 16;

/// The BIP-39 word counts.
const WORD_COUNTS: [usize; 5] = [12, 15, 18, 21, 24];

/// One secp256k1 context for the crate's key derivations.
pub(crate) fn secp() -> &'static Secp256k1<All> {
    static SECP: OnceLock<Secp256k1<All>> = OnceLock::new();
    SECP.get_or_init(Secp256k1::new)
}

/// Erases an extended private key's secret parts before it is dropped.
pub(crate) fn erase(x: &mut Xpriv) {
    x.private_key.non_secure_erase();
    let code: &mut [u8; 32] = x.chain_code.as_mut();
    code.zeroize();
}

/// A BIP-39 wordlist language, in ms-codec's `MNEM_LANGUAGE_NAMES` order
/// (the `0x02` plate's language byte, and BIP-85's language code).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SeedLanguage {
    /// `english` (byte 0).
    English,
    /// `japanese` (1).
    Japanese,
    /// `korean` (2).
    Korean,
    /// `spanish` (3).
    Spanish,
    /// `chinese-simplified` (4).
    ChineseSimplified,
    /// `chinese-traditional` (5).
    ChineseTraditional,
    /// `french` (6).
    French,
    /// `italian` (7).
    Italian,
    /// `czech` (8).
    Czech,
    /// `portuguese` (9).
    Portuguese,
}

impl SeedLanguage {
    /// The ten languages, in ms-codec's language-byte order.
    pub const ALL: [SeedLanguage; 10] = [
        SeedLanguage::English,
        SeedLanguage::Japanese,
        SeedLanguage::Korean,
        SeedLanguage::Spanish,
        SeedLanguage::ChineseSimplified,
        SeedLanguage::ChineseTraditional,
        SeedLanguage::French,
        SeedLanguage::Italian,
        SeedLanguage::Czech,
        SeedLanguage::Portuguese,
    ];

    /// The language of a `0x02` plate's language byte, looked up **by name**
    /// in ms-codec's `MNEM_LANGUAGE_NAMES` (plan D8 (a): ms-codec's order and
    /// bip39's differ). `None` above 9.
    pub fn from_mnem_byte(byte: u8) -> Option<SeedLanguage> {
        let name = ms_codec::consts::MNEM_LANGUAGE_NAMES.get(usize::from(byte))?;
        SeedLanguage::from_token(name).ok()
    }

    /// The `--seed-language` token: ms-codec's name (`english`,
    /// `chinese-simplified`, …).
    pub fn token(self) -> &'static str {
        match self {
            SeedLanguage::English => "english",
            SeedLanguage::Japanese => "japanese",
            SeedLanguage::Korean => "korean",
            SeedLanguage::Spanish => "spanish",
            SeedLanguage::ChineseSimplified => "chinese-simplified",
            SeedLanguage::ChineseTraditional => "chinese-traditional",
            SeedLanguage::French => "french",
            SeedLanguage::Italian => "italian",
            SeedLanguage::Czech => "czech",
            SeedLanguage::Portuguese => "portuguese",
        }
    }

    /// Parses a `--seed-language` token (ms-codec's ten names).
    pub fn from_token(token: &str) -> Result<SeedLanguage, Error> {
        SeedLanguage::ALL
            .into_iter()
            .find(|l| l.token() == token)
            .ok_or_else(|| Error::SeedLanguageUnknown(token.to_owned()))
    }

    /// The name printed in prose ("a Spanish BIP-39 phrase"): BIP-85's
    /// language table names (*default*, errata E29).
    pub fn display(self) -> &'static str {
        match self {
            SeedLanguage::English => "English",
            SeedLanguage::Japanese => "Japanese",
            SeedLanguage::Korean => "Korean",
            SeedLanguage::Spanish => "Spanish",
            SeedLanguage::ChineseSimplified => "Chinese (Simplified)",
            SeedLanguage::ChineseTraditional => "Chinese (Traditional)",
            SeedLanguage::French => "French",
            SeedLanguage::Italian => "Italian",
            SeedLanguage::Czech => "Czech",
            SeedLanguage::Portuguese => "Portuguese",
        }
    }

    /// The bip39 crate's language, mapped by name.
    pub fn bip39(self) -> bip39::Language {
        match self {
            SeedLanguage::English => bip39::Language::English,
            SeedLanguage::Japanese => bip39::Language::Japanese,
            SeedLanguage::Korean => bip39::Language::Korean,
            SeedLanguage::Spanish => bip39::Language::Spanish,
            SeedLanguage::ChineseSimplified => bip39::Language::SimplifiedChinese,
            SeedLanguage::ChineseTraditional => bip39::Language::TraditionalChinese,
            SeedLanguage::French => bip39::Language::French,
            SeedLanguage::Italian => bip39::Language::Italian,
            SeedLanguage::Czech => bip39::Language::Czech,
            SeedLanguage::Portuguese => bip39::Language::Portuguese,
        }
    }

    /// Whether the list is one of the six Latin-script lists (spec §5c:
    /// "English, Spanish, French, Italian, Czech, Portuguese").
    pub fn is_latin(self) -> bool {
        matches!(
            self,
            SeedLanguage::English
                | SeedLanguage::Spanish
                | SeedLanguage::French
                | SeedLanguage::Italian
                | SeedLanguage::Czech
                | SeedLanguage::Portuguese
        )
    }

    /// The 2,048 words of the list (NFKD, as BIP-39 publishes them).
    pub fn words(self) -> &'static [&'static str; 2048] {
        self.bip39().word_list()
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// A word stripped of combining marks and lower-cased (spec §5c).
fn strip(word: &str) -> String {
    word.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// One list's lookup tables.
struct WordIndex {
    exact: HashMap<&'static str, u16>,
    stripped: HashMap<String, u16>,
    prefix: HashMap<String, u16>,
}

fn word_index(language: SeedLanguage) -> &'static WordIndex {
    static INDEX: OnceLock<Vec<WordIndex>> = OnceLock::new();
    let all = INDEX.get_or_init(|| {
        SeedLanguage::ALL
            .into_iter()
            .map(|l| {
                let mut ix = WordIndex {
                    exact: HashMap::new(),
                    stripped: HashMap::new(),
                    prefix: HashMap::new(),
                };
                for (i, w) in l.words().iter().enumerate() {
                    let i = i as u16;
                    ix.exact.insert(w, i);
                    if l.is_latin() {
                        let s = strip(w);
                        let p: String = s.chars().take(4).collect();
                        if p.chars().count() == 4 {
                            ix.prefix.insert(p, i);
                        }
                        ix.stripped.insert(s, i);
                    }
                }
                ix
            })
            .collect()
    });
    &all[language.index()]
}

/// Which kind an accepted ms1 seed plate is (spec §1a: "`mr` **accepts two
/// kinds**").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlateKind {
    /// `0x00` ‖ entropy.
    Entropy,
    /// `0x02` ‖ language ‖ entropy.
    Mnem(SeedLanguage),
}

/// An ms1 seed plate, decoded. Its entropy is scrubbed on drop and never
/// printed.
pub struct Ms1Plate {
    kind: PlateKind,
    entropy: Zeroizing<Vec<u8>>,
}

impl std::fmt::Debug for Ms1Plate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ms1Plate")
            .field("kind", &self.kind)
            .field(
                "entropy",
                &format_args!("[REDACTED; {} bytes]", self.entropy.len()),
            )
            .finish()
    }
}

impl Ms1Plate {
    /// The plate's kind.
    pub fn kind(&self) -> PlateKind {
        self.kind
    }

    /// The seed letter: the top 4 bits of the plate's entropy (spec §5c:
    /// "`mr` decodes the plate and reads the letter from the top 4 bits of
    /// its entropy"), never its label.
    pub fn letter(&self) -> u8 {
        letter_of(&self.entropy)
    }

    /// The mnemonic's word count (12, 15, 18, 21 or 24).
    pub fn word_count(&self) -> usize {
        self.entropy.len() * 3 / 4
    }

    /// The plate's entropy (a root's, spec §5c *Root mode*).
    pub(crate) fn entropy(&self) -> &[u8] {
        &self.entropy
    }
}

/// Whether a `--seeds` input is an ms1 plate: without its display
/// separators it starts with `ms1`, either case (ms-cli's `--group-size` 1
/// or 2 puts one inside `ms1`, review r1-N-2).
pub fn is_ms1(s: &str) -> bool {
    ms1_unbroken(s)
        .get(..3)
        .is_some_and(|p| p.eq_ignore_ascii_case("ms1"))
}

/// Whether `s`, without its display separators, is `m` or `ms` (either
/// case): the start of an ms1 plate that a comma split inside its `ms1`.
fn is_ms1_start(s: &str) -> bool {
    let u = ms1_unbroken(s);
    !u.is_empty()
        && u.len() < 3
        && "ms1"
            .get(..u.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(&u))
}

/// Whether the pieces `rest` begin a new ms1 plate: their characters,
/// without separators, start `ms1`. `1` is not a bech32 character, so it
/// never falls inside a plate's data: a piece run that reads `ms1` is the
/// next plate's start, at any group size (review r1-N-2).
fn starts_ms1(rest: &[&str]) -> bool {
    let mut head = Zeroizing::new(String::with_capacity(16));
    for p in rest {
        if p.chars().any(char::is_whitespace) && !head.is_empty() {
            break;
        }
        let room = 3 - head.chars().count();
        head.extend(
            p.chars()
                .filter(|c| !c.is_whitespace() && *c != '-')
                .take(room),
        );
        if head.chars().count() >= 3 {
            break;
        }
    }
    head.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("ms1"))
}

/// The bech32 characters (BIP 173), lower case.
const BECH32_CHARS: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// An ms1 input without its display separators (errata E51 item 11): every
/// whitespace character and `-`, as ms-cli strips them on intake (ms-codec
/// `looks_like_ms1`; its third separator, `,`, splits `--seeds` and is
/// rejoined by [`join_ms1_groups`]).
fn ms1_unbroken(s: &str) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity(s.len()));
    out.extend(s.chars().filter(|c| !c.is_whitespace() && *c != '-'));
    out
}

/// Whether a `--seeds` piece is a group of a comma-grouped ms1 plate: a
/// run of bech32 characters (either case) and `-` with no whitespace, not
/// itself starting `ms1`. Such a piece is never a seed by itself (words
/// are 12 or more, separated by spaces).
///
/// A `1` is admitted only while the plate before it still lacks its own
/// (`one_ok`: it is `m` or `ms`, a comma split inside `ms1`): data holds no
/// `1`, so a piece with one after that is another string, an mr1 card or an
/// mk1 plate, not a group (errata E54 R4-8 (b); journey J7 M-3).
fn is_ms1_group(s: &str, one_ok: bool) -> bool {
    let t = s.trim();
    !t.is_empty()
        && !is_ms1(t)
        && t.chars().all(|c| {
            c == '-'
                || (c == '1' && one_ok)
                || (c.is_ascii() && BECH32_CHARS.contains(c.to_ascii_lowercase()))
        })
}

/// `--seeds` with a comma-grouped ms1 plate rejoined (errata E51 item 11):
/// `ms encode --separator comma` engraves `ms10e,ntrs,…`, which `--seeds`
/// splits at each comma; each piece that follows an ms1 piece and is one
/// of its groups (`is_ms1_group`) is appended to it.
pub fn join_ms1_groups(inputs: &[&str]) -> Zeroizing<Vec<String>> {
    join_ms1_groups_from(inputs).0
}

/// [`join_ms1_groups`] with, for each joined input, the index in `inputs`
/// (from 0) of the first piece it was made of (errata E53 M-k: the
/// command-line origin of the pieces is told by input).
fn join_ms1_groups_from(inputs: &[&str]) -> (Zeroizing<Vec<String>>, Vec<usize>) {
    let mut out: Zeroizing<Vec<String>> = Zeroizing::new(Vec::with_capacity(inputs.len()));
    let mut firsts = Vec::with_capacity(inputs.len());
    for (i, s) in inputs.iter().enumerate() {
        match out.last_mut() {
            Some(last)
                if (is_ms1(last) || is_ms1_start(last))
                    && is_ms1_group(s, is_ms1_start(last))
                    && !starts_ms1(&inputs[i..]) =>
            {
                // Sized up front, so no reallocation leaves a copy behind.
                let mut joined = String::with_capacity(last.len() + s.len());
                joined.push_str(last);
                joined.push_str(s.trim());
                let mut old = std::mem::replace(last, joined);
                old.zeroize();
            }
            _ => {
                out.push((*s).to_owned());
                firsts.push(i);
            }
        }
    }
    (out, firsts)
}

/// Decodes seed input `n` (its position in `--seeds`, from 1) as an ms1
/// plate (spec §1a). Accepts `0x00` and `0x02` plates (id `entr`, threshold
/// 0); refuses a `0x03` hashlock preimage ([`Error::SeedMs1Preimage`]), one
/// share of a K-of-N set ([`Error::SeedMs1Share`]; at share index `s`, the
/// secret share, [`Error::SeedMs1SecretShare`]), a BIP 93 master seed
/// ([`Error::SeedMs1MasterSeed`]: ms-codec's `inspect` parses it as a BIP 93
/// string with HRP `ms` and `decode` rejects it by length, prefix or id), and
/// reports any other failure as ms-codec does ([`Error::SeedMs1`]).
pub fn read_ms1(n: usize, s: &str) -> Result<Ms1Plate, Error> {
    // The engraved form (errata E51 item 11): `ms encode`'s engraving card
    // groups the string with spaces or hyphens (`--separator`), and ms-cli
    // strips them on intake; the case is left as typed, so BIP 93's
    // all-upper or all-lower rule still applies.
    let unbroken = ms1_unbroken(s);
    let s = unbroken.as_str();
    match ms_codec::decode(s) {
        Ok((_, mut payload)) => match &mut payload {
            ms_codec::Payload::Entr(e) => Ok(Ms1Plate {
                kind: PlateKind::Entropy,
                entropy: Zeroizing::new(std::mem::take(e)),
            }),
            ms_codec::Payload::Mnem { language, entropy } => {
                let entropy = Zeroizing::new(std::mem::take(entropy));
                let language =
                    SeedLanguage::from_mnem_byte(*language).ok_or_else(|| Error::SeedMs1 {
                        n,
                        reason: format!("unknown wordlist language byte {language}"),
                    })?;
                Ok(Ms1Plate {
                    kind: PlateKind::Mnem(language),
                    entropy,
                })
            }
            ms_codec::Payload::Preimage(_) => Err(Error::SeedMs1Preimage(n)),
            _ => Err(Error::SeedMs1 {
                n,
                reason: "an ms1 payload kind this version of mr does not read".into(),
            }),
        },
        Err(ms_codec::Error::IsShareNotSingleString { threshold, index }) => {
            if index.eq_ignore_ascii_case(&'s') {
                Err(Error::SeedMs1SecretShare { n, threshold })
            } else {
                Err(Error::SeedMs1Share(n))
            }
        }
        // Another release's `ms1`: its own text (the version rule).
        Err(
            e @ (ms_codec::Error::UnknownVersion { .. } | ms_codec::Error::UnknownKind { .. }),
        ) => Err(Error::SeedMs1Unread {
            n,
            reason: e.to_string(),
        }),
        Err(
            e @ (ms_codec::Error::UnexpectedStringLength { .. }
            | ms_codec::Error::ReservedTagNotEmittedInV01 { .. }
            | ms_codec::Error::UnknownTag { .. }),
        ) => {
            if ms_codec::inspect(s).is_ok_and(|r| r.hrp == ms_codec::consts::HRP) {
                Err(Error::SeedMs1MasterSeed(n))
            } else if matches!(e, ms_codec::Error::UnexpectedStringLength { .. })
                && s.get(..3).is_some_and(|h| h.eq_ignore_ascii_case("ms1"))
            {
                // A character left out or added (errata E54 nits; journey
                // J7 N-4): the count, never the plate.
                Err(Error::SeedMs1 {
                    n,
                    reason: format!(
                        "the ms1 plate has {} characters, and no ms1 plate has that many: a character is left out or added; count its characters against the engraving (`ms repair --ms1 -` corrects substituted characters only; after entering the ms1 string press Enter, then ctrl+d, or ctrl+z then Enter on Windows)",
                        s.chars().count()
                    ),
                })
            } else {
                Err(Error::SeedMs1 {
                    n,
                    reason: e.to_string(),
                })
            }
        }
        // ms-codec prints the case and one character of the plate; a fixed
        // text quotes none (errata E47, review r1-N-3; BIP 93: "entirely
        // uppercase or entirely lowercase").
        Err(ms_codec::Error::Codex32(ms_codec::codex32::Error::InvalidCase(..))) => {
            Err(Error::SeedMs1 {
                n,
                reason: "the plate mixes upper and lower case (BIP 93: a codex32 string is \
                         entirely one or the other): type it again in one case: \
                         all lower case, as `ms encode` prints it"
                    .into(),
            })
        }
        // A mistyped plate: ms-codec's text ("invalid short checksum
        // (input withheld)") names no next step (errata E52 R2-S6; J7 F7).
        Err(ms_codec::Error::Codex32(ms_codec::codex32::Error::InvalidChecksum { .. })) => {
            Err(Error::SeedMs1 {
                n,
                reason: "the ms1 plate does not verify: check it character by character against \
                         its engraving; `ms repair --ms1 -` corrects substitutions \
                         (after entering the ms1 string press Enter, then ctrl+d, or ctrl+z then Enter on Windows)"
                    .into(),
            })
        }
        Err(e) => Err(Error::SeedMs1 {
            n,
            reason: e.to_string(),
        }),
    }
}

/// The list index a typed word matches in `language` (spec §5c), or `None`.
/// The word is NFKD-normalised here.
pub fn match_word(language: SeedLanguage, typed: &str) -> Option<u16> {
    let ix = word_index(language);
    let t = nfkd_z(typed);
    if let Some(i) = ix.exact.get(t.as_str()) {
        return Some(*i);
    }
    if !language.is_latin() {
        return None;
    }
    let s = Zeroizing::new(strip(&t));
    if let Some(i) = ix.stripped.get(s.as_str()) {
        return Some(*i);
    }
    if s.chars().count() == 4 {
        return ix.prefix.get(s.as_str()).copied();
    }
    None
}

/// `text` in NFKD, built into a buffer sized up front (a buffer that must
/// grow is replaced by a larger `Zeroizing` one), so no half-built copy of
/// typed words is freed unwiped.
fn nfkd_z(text: &str) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity(text.len() * 3 + 8));
    for c in text.nfkd() {
        if out.len() + c.len_utf8() > out.capacity() {
            let mut bigger = Zeroizing::new(String::with_capacity(out.capacity() * 2 + 8));
            bigger.push_str(&out);
            out = bigger;
        }
        out.push(c);
    }
    out
}

/// The NFKD tokens of typed words.
fn tokens(text: &str) -> Zeroizing<Vec<String>> {
    let norm = nfkd_z(text);
    Zeroizing::new(norm.split_whitespace().map(str::to_owned).collect())
}

/// The entropy of typed words read in one list, when every word matches and
/// the checksum holds.
fn parse_in(language: SeedLanguage, words: &[String]) -> Option<Zeroizing<Vec<u8>>> {
    if !WORD_COUNTS.contains(&words.len()) {
        return None;
    }
    let mut idx = Zeroizing::new(Vec::with_capacity(words.len()));
    for w in words {
        idx.push(match_word(language, w)?);
    }
    let total = words.len() * 11;
    let ent_bits = total * 32 / 33;
    let mut entropy = Zeroizing::new(vec![0u8; ent_bits / 8]);
    let bit = |k: usize| -> bool { (idx[k / 11] >> (10 - k % 11)) & 1 == 1 };
    for k in 0..ent_bits {
        if bit(k) {
            entropy[k / 8] |= 0x80 >> (k % 8);
        }
    }
    let check = Zeroizing::new(sha256::Hash::hash(&entropy).to_byte_array());
    for k in ent_bits..total {
        let c = k - ent_bits;
        if bit(k) != ((check[c / 8] >> (7 - c % 8)) & 1 == 1) {
            return None;
        }
    }
    Some(entropy)
}

/// Why typed words are no valid phrase in any list, naming no word (errata
/// E51 "fix-list Minors and Nits"; journeys J1 #7, J7 F9): the word count
/// when it is no BIP-39 count; else, in the list that matches the most
/// words (the first in ms-codec order on a tie), the positions of the words
/// not in it; else a checksum that fails.
fn invalid_why(words: &[String]) -> String {
    let k = words.len();
    if !WORD_COUNTS.contains(&k) {
        return format!(
            "{k} {}, and a BIP-39 phrase has 12, 15, 18, 21 or 24",
            if k == 1 { "word" } else { "words" }
        );
    }
    let mut best: Option<(SeedLanguage, Vec<usize>)> = None;
    for l in SeedLanguage::ALL {
        let missing: Vec<usize> = words
            .iter()
            .enumerate()
            .filter(|(_, w)| match_word(l, w).is_none())
            .map(|(i, _)| i + 1)
            .collect();
        if best.as_ref().is_none_or(|(_, m)| missing.len() < m.len()) {
            best = Some((l, missing));
        }
    }
    let Some((l, missing)) = best else {
        return String::new();
    };
    if missing.len() == k {
        return "none of its words is in a BIP-39 list".to_owned();
    }
    match missing.as_slice() {
        [] => format!(
            "every word is in the {} list, but the checksum fails: a word is wrong (another list word) or two words are swapped",
            l.display()
        ),
        [p] => format!(
            "word {p} is not in the {} list, the list the other words are in: check word {p} against your backup",
            l.display()
        ),
        ps => {
            let (last, head) = ps.split_last().expect("two or more");
            let head: Vec<String> = head.iter().map(ToString::to_string).collect();
            format!(
                "words {} and {last} are not in the {} list, the list most of the words are in: check them against your backup",
                head.join(", "),
                l.display()
            )
        }
    }
}

/// The lists in which every typed word matches and the checksum holds, in
/// ms-codec order.
pub fn valid_lists(text: &str) -> Vec<SeedLanguage> {
    let words = tokens(text);
    SeedLanguage::ALL
        .into_iter()
        .filter(|l| parse_in(*l, &words).is_some())
        .collect()
}

/// The canonical sentence of entropy in a list: the list's words, U+0020
/// joined (NFKD, as BIP-39 publishes them). **Secret.**
fn sentence(language: SeedLanguage, entropy: &[u8]) -> Result<Zeroizing<String>, Error> {
    let m = bip39::Mnemonic::from_entropy_in(language.bip39(), entropy)
        .map_err(|_| Error::Derivation(format!("BIP-39 entropy of {} bytes", entropy.len())))?;
    // Sized up front: a growing buffer would free its old block, half the
    // sentence, unwiped.
    let mut s = Zeroizing::new(String::with_capacity(
        m.words().map(|w| w.len() + 1).sum::<usize>(),
    ));
    for (i, w) in m.words().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(w);
    }
    Ok(s)
}

fn list_names(lists: &[SeedLanguage]) -> String {
    lists
        .iter()
        .map(|l| l.display())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Where a seed came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedSource {
    /// A `0x00` ms1 plate; `language_given` when `--seed-language` named its
    /// language.
    Ms1Entropy {
        /// Whether `--seed-language` was given for it.
        language_given: bool,
    },
    /// A `0x02` ms1 plate.
    Ms1Mnem,
    /// Typed words.
    Words,
    /// A BIP-85 child `mr` derived (spec §1a "BIP-85 convention").
    Child {
        /// The parent's input position (0 when the parent is not an input).
        parent: usize,
        /// The child's length.
        length: ChildLength,
        /// The child's index.
        index: u32,
    },
}

/// One seed, after its passphrase: what seating, kits and the guardrails
/// use. Secrets are scrubbed on drop and never printed by `Debug`.
#[derive(Clone)]
pub struct Seed {
    positions: Vec<usize>,
    sources: Vec<SeedSource>,
    language: SeedLanguage,
    entropy: Zeroizing<Vec<u8>>,
    passphrase: Zeroizing<String>,
    seed: Zeroizing<[u8; 64]>,
    fingerprint: Fingerprint,
}

impl std::fmt::Debug for Seed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Seed")
            .field("positions", &self.positions)
            .field("sources", &self.sources)
            .field("language", &self.language)
            .field("letter", &letter_char(self.letter()))
            .field("words", &self.word_count())
            .field("master_fingerprint", &self.fingerprint)
            .finish_non_exhaustive()
    }
}

impl Seed {
    /// A seed from entropy in `language` with `passphrase` (no input
    /// position): BIP-39's seed of the canonical sentence, U+0020-joined and
    /// NFKD, with the NFKD passphrase.
    pub fn from_entropy(
        language: SeedLanguage,
        entropy: &[u8],
        passphrase: &str,
    ) -> Result<Seed, Error> {
        let m = bip39::Mnemonic::from_entropy_in(language.bip39(), entropy)
            .map_err(|_| Error::Derivation(format!("BIP-39 entropy of {} bytes", entropy.len())))?;
        let seed = Zeroizing::new(m.to_seed(passphrase));
        let mut master = Xpriv::new_master(bitcoin::NetworkKind::Main, &seed[..])
            .map_err(|e| Error::Derivation(e.to_string()))?;
        let fingerprint = master.fingerprint(secp());
        erase(&mut master);
        Ok(Seed {
            positions: Vec::new(),
            sources: Vec::new(),
            language,
            entropy: Zeroizing::new(entropy.to_vec()),
            passphrase: Zeroizing::new(passphrase.to_owned()),
            seed,
            fingerprint,
        })
    }

    /// Its input positions in `--seeds` (from 1; several after a merge; none
    /// for a derived child).
    pub fn positions(&self) -> &[usize] {
        &self.positions
    }

    /// Its first input position (0 for a derived child).
    pub fn position(&self) -> usize {
        self.positions.first().copied().unwrap_or(0)
    }

    /// Where it came from, one per position.
    pub fn sources(&self) -> &[SeedSource] {
        &self.sources
    }

    /// Its wordlist language.
    pub fn language(&self) -> SeedLanguage {
        self.language
    }

    /// Its letter: the top 4 bits of its entropy (spec §5c).
    pub fn letter(&self) -> u8 {
        self.entropy.first().map_or(0, |b| b >> 4)
    }

    /// Its word count.
    pub fn word_count(&self) -> usize {
        self.entropy.len() * 3 / 4
    }

    /// The 64-byte BIP-39 seed: **secret**, for key derivation and the
    /// tests only.
    pub fn seed_bytes(&self) -> &[u8; 64] {
        &self.seed
    }

    /// Its BIP-32 master fingerprint (with its passphrase).
    pub fn master_fingerprint(&self) -> Fingerprint {
        self.fingerprint
    }

    /// The account xpub at `path` on `network`, with its real depth, parent
    /// fingerprint and child number.
    pub fn xpub_at(&self, path: &DerivationPath, network: Network) -> Result<Xpub, Error> {
        let kind = bitcoin::NetworkKind::from(network.to_bitcoin());
        let mut master = Xpriv::new_master(kind, &self.seed[..])
            .map_err(|e| Error::Derivation(e.to_string()))?;
        let child = master.derive_priv(secp(), path);
        erase(&mut master);
        let mut child = child.map_err(|e| Error::Derivation(e.to_string()))?;
        let xpub = Xpub::from_priv(secp(), &child);
        erase(&mut child);
        Ok(xpub)
    }

    fn word1_index(&self) -> usize {
        let e0 = usize::from(self.entropy.first().copied().unwrap_or(0));
        let e1 = usize::from(self.entropy.get(1).copied().unwrap_or(0));
        (e0 << 3) | (e1 >> 5)
    }

    /// Word 1 in the seed's own list (printed beside its letter).
    pub fn word1(&self) -> &'static str {
        self.language.words()[self.word1_index()]
    }

    /// The 128 words of its letter's block in its own list.
    pub fn block_words(&self) -> Vec<&'static str> {
        let l = usize::from(self.letter());
        self.language.words()[l * 128..l * 128 + 128].to_vec()
    }

    /// Whether it was given with a BIP-39 passphrase (spec §5c: a hot-child
    /// parent that fills no seat and has one is asked it twice).
    pub fn has_passphrase(&self) -> bool {
        !self.passphrase.is_empty()
    }

    /// Whether `typed` gives this seed: its entropy with `typed` as the
    /// passphrase derives the same BIP-39 seed (spec §5c, the second asking
    /// of a no-seat parent's passphrase). Neither passphrase is kept.
    pub fn passphrase_gives(&self, typed: &str) -> bool {
        Seed::from_entropy(self.language, &self.entropy, typed).is_ok_and(|s| s.same_seed(self))
    }

    /// Whether two seeds are the same seed: equal 64-byte BIP-39 seeds (spec
    /// §5c: the merge is "on what decides the keys").
    pub fn same_seed(&self, other: &Seed) -> bool {
        self.seed[..] == other.seed[..]
    }

    /// The canonical words, U+0020-joined: **secret**, for the "read as"
    /// print and the tests only.
    pub fn words_text(&self) -> Zeroizing<String> {
        sentence(self.language, &self.entropy).unwrap_or_default()
    }

    /// [`passphrase_has_edge`] of this seed's passphrase.
    pub fn passphrase_has_edge(&self) -> bool {
        passphrase_has_edge(&self.passphrase)
    }

    /// The same entropy and passphrase read in another list (another seed,
    /// spec §1a), for the recovery hint.
    pub fn in_language(&self, language: SeedLanguage) -> Result<Seed, Error> {
        let mut s = Seed::from_entropy(language, &self.entropy, &self.passphrase)?;
        s.positions = self.positions.clone();
        s.sources = self.sources.clone();
        Ok(s)
    }

    /// The same entropy and list with `passphrase` in place of its own,
    /// keeping its input positions and sources (spec §7 `verify`, the
    /// parentage form: seed L's passphrase, taken at the prompt or by
    /// `--passphrase`; spec PR 51).
    pub fn with_passphrase(&self, passphrase: &str) -> Result<Seed, Error> {
        let mut s = Seed::from_entropy(self.language, &self.entropy, passphrase)?;
        s.positions = self.positions.clone();
        s.sources = self.sources.clone();
        Ok(s)
    }

    /// BIP-85 child `length`/`index` of this seed (spec §1a "BIP-85
    /// convention": `m/83696968'/39'/0'/{12,24}'/{i}'`, English, no
    /// passphrase of its own). It depends on this seed's passphrase.
    pub fn bip85_child(&self, length: ChildLength, index: u32) -> Result<Seed, Error> {
        let mut master = Xpriv::new_master(bitcoin::NetworkKind::Main, &self.seed[..])
            .map_err(|e| Error::Derivation(e.to_string()))?;
        let entropy = crate::bip85::bip39_entropy(&master, length.words(), index);
        erase(&mut master);
        let entropy = entropy?;
        let mut child = Seed::from_entropy(SeedLanguage::English, &entropy, "")?;
        child.sources = vec![SeedSource::Child {
            parent: self.position(),
            length,
            index,
        }];
        Ok(child)
    }

    /// For a derived child: its parent position, length and index.
    pub fn child_of(&self) -> Option<(usize, ChildLength, u32)> {
        self.sources.iter().find_map(|s| match s {
            SeedSource::Child {
                parent,
                length,
                index,
            } => Some((*parent, *length, *index)),
            _ => None,
        })
    }
}

/// Which side of the tool reads the seeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SeedMode {
    /// `create` and `upgrade`: 12-word seeds need `--accept-12-word <n>`.
    Writer,
    /// Every other verb: "Recovery never refuses a seed for its length".
    #[default]
    Recovery,
}

/// How a `--passphrase` names its seed (spec §5c: "Passphrases are keyed by
/// input position").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassphraseKey {
    /// `--passphrase <n>=…`, the n-th seed given (from 1).
    Position(usize),
    /// `--passphrase <letter>=…`, only when exactly one given seed has that
    /// letter.
    Letter(u8),
}

/// The per-seed flags of a verb that takes `--seeds`.
#[derive(Clone, Default)]
pub struct SeedOptions {
    /// Writer or recovery.
    pub mode: SeedMode,
    /// `--seed-language <n>=<lang>`.
    pub seed_language: BTreeMap<usize, SeedLanguage>,
    /// `--accept-seed-language <n>`.
    pub accept_seed_language: BTreeSet<usize>,
    /// `--accept-12-word <n>`.
    pub accept_12_word: BTreeSet<usize>,
    /// `--passphrase …=…`, in the order given.
    pub passphrases: Vec<(PassphraseKey, Zeroizing<String>)>,
    /// The flag that gave `passphrases` entry k (`"--passphrase-stdin"` or
    /// `"--passphrase-file"`), named by the refusals of that entry; an entry
    /// with no flag at its index is `--passphrase`'s (spec §18 item 8).
    pub passphrase_flags: Vec<&'static str>,
    /// The command line's own breaks between `--seeds` inputs (errata E53
    /// M-k): input positions `n` (from 1) after which the next input began
    /// a new command-line word, rather than following a comma inside the
    /// same word. A run of one-word inputs that crosses one of these was
    /// split by the shell ([`Error::SeedWordsShellSplit`]); a run that
    /// crosses none was joined by commas ([`Error::SeedWordsCommaJoined`]).
    /// Empty (the default) when the origin is not known: commas are blamed.
    pub argv_breaks: BTreeSet<usize>,
}

impl SeedOptions {
    /// The flag that gave `passphrases` entry `i`.
    fn passphrase_flag(&self, i: usize) -> &'static str {
        self.passphrase_flags
            .get(i)
            .copied()
            .unwrap_or("--passphrase")
    }
}

impl std::fmt::Debug for SeedOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SeedOptions")
            .field("mode", &self.mode)
            .field("seed_language", &self.seed_language)
            .field("accept_seed_language", &self.accept_seed_language)
            .field("accept_12_word", &self.accept_12_word)
            .field(
                "passphrases",
                &self.passphrases.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
            )
            .finish()
    }
}

/// The seeds of a run, merged, and what reading them prints. Its `Debug`
/// shows the seeds (redacted) and only the number of prints, which may carry
/// typed words; the prints are scrubbed on drop.
#[derive(Default)]
pub struct SeedSet {
    /// The seeds, in order of their first position.
    pub seeds: Vec<Seed>,
    /// The prints: expanded words, one-sentence notes, consent warnings, the
    /// 12-word acceptance.
    pub prints: Zeroizing<Vec<String>>,
}

impl std::fmt::Debug for SeedSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SeedSet")
            .field("seeds", &self.seeds)
            .field("prints", &format_args!("[{} lines]", self.prints.len()))
            .finish()
    }
}

impl SeedSet {
    /// The given seeds with letter `letter`.
    pub fn with_letter(&self, letter: u8) -> Vec<&Seed> {
        self.seeds.iter().filter(|s| s.letter() == letter).collect()
    }

    /// The seed at input position `n`.
    pub fn at_position(&self, n: usize) -> Option<&Seed> {
        self.seeds.iter().find(|s| s.positions.contains(&n))
    }
}

/// Whether typed `given` words, trimmed, lower-cased and joined by single
/// spaces, are `sentence` exactly (nothing prefix-, accent- or case-expanded).
/// Compares char by char, so no copy of either is made.
fn given_as_sentence(given: &[String], sentence: &str) -> bool {
    let mut want = sentence.chars();
    for (i, w) in given.iter().enumerate() {
        if i > 0 && want.next() != Some(' ') {
            return false;
        }
        for c in w.chars().flat_map(char::to_lowercase) {
            if want.next() != Some(c) {
                return false;
            }
        }
    }
    want.next().is_none()
}

/// One input, read.
struct Input {
    source: SeedSource,
    language: SeedLanguage,
    entropy: Zeroizing<Vec<u8>>,
}

/// Reads typed words (spec §5c "Which language typed words are in").
fn read_words(
    n: usize,
    text: &str,
    forced: Option<SeedLanguage>,
    prints: &mut Vec<String>,
) -> Result<Input, Error> {
    use std::fmt::Write as _;
    let words = tokens(text);
    // A stray comma leaves an empty seed (errata E54 nits; journey J1 N-c).
    if words.is_empty() {
        return Err(Error::SeedEmpty(n));
    }
    let mut one_sentence = None;
    let (language, entropy) = if let Some(l) = forced {
        let e = parse_in(l, &words).ok_or(Error::SeedWordsNotInLanguage {
            n,
            language: l.display(),
            token: l.token(),
        })?;
        (l, e)
    } else {
        let mut read: Vec<(SeedLanguage, Zeroizing<Vec<u8>>)> = SeedLanguage::ALL
            .into_iter()
            .filter_map(|l| parse_in(l, &words).map(|e| (l, e)))
            .collect();
        if read.is_empty() {
            return Err(Error::SeedWordsInvalid(n, invalid_why(&words)));
        }
        if read.len() > 1 {
            let lists: Vec<SeedLanguage> = read.iter().map(|(l, _)| *l).collect();
            let first = sentence(read[0].0, &read[0].1)?;
            for (l, e) in &read[1..] {
                if *sentence(*l, e)? != *first {
                    return Err(Error::SeedWordsAmbiguous {
                        n,
                        lists: list_names(&lists),
                    });
                }
            }
            // One sentence, but a shared word can sit in different blocks
            // of the lists: the letter would depend on the reading (the
            // M10a fold, AB M-2).
            if read
                .iter()
                .any(|(_, e)| letter_of(e) != letter_of(&read[0].1))
            {
                return Err(Error::SeedWordsLetterAmbiguous {
                    n,
                    lists: list_names(&lists),
                    letters: {
                        // Each distinct letter once, in reading order: "K
                        // and L" (spec §5c, r43 M-11).
                        let mut ls: Vec<char> = Vec::new();
                        for (_, e) in &read {
                            let c = letter_char(letter_of(e));
                            if !ls.contains(&c) {
                                ls.push(c);
                            }
                        }
                        let ls: Vec<String> = ls.iter().map(char::to_string).collect();
                        match ls.split_last() {
                            Some((last, rest)) if !rest.is_empty() => {
                                format!("{} and {last}", rest.join(", "))
                            }
                            _ => ls.concat(),
                        }
                    },
                });
            }
            one_sentence = Some(one_sentence_print(n, &lists));
        }
        read.remove(0)
    };
    // Written into a buffer sized up front, so that no reallocation leaves
    // an unscrubbed copy of the words behind (the M10a fold, AB M-7).
    let canon = sentence(language, &entropy)?;
    let mut line = String::with_capacity(canon.len() + 64);
    if given_as_sentence(&words, &canon) {
        // The words typed are the canonical sentence: printing them again
        // adds nothing and echoes a seed (architect R5, 2026-11-24).
        let _ = write!(line, "seed {n} read as {}: as given", language.display());
    } else {
        let _ = write!(line, "seed {n} read as {}: {}", language.display(), *canon);
    }
    prints.push(line);
    prints.extend(one_sentence);
    Ok(Input {
        source: SeedSource::Words,
        language,
        entropy,
    })
}

/// What a value looks like when it may be seed material, for a refusal
/// that never echoes it (review M11 I-3, r2 N-I-1, N-m-1; errata E53
/// M-l): "an ms1 string" when a token starts `ms1`, "seed words (n words,
/// not echoed)" when a token is a word of some BIP-39 list (spec §5c's
/// matching). Tokens are split on whitespace and commas, so a comma-joined
/// phrase counts too. `None` for anything else.
pub fn looks_like_seed(s: &str) -> Option<String> {
    let tokens: Vec<&str> = s
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .collect();
    if tokens
        .iter()
        .any(|t| t.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("ms1")))
    {
        return Some("an ms1 string (not echoed)".into());
    }
    let word = tokens.iter().any(|t| {
        SeedLanguage::ALL
            .into_iter()
            .any(|l| match_word(l, t).is_some())
    });
    let n = tokens.len();
    word.then(|| {
        format!(
            "seed words ({n} word{}, not echoed)",
            if n == 1 { "" } else { "s" }
        )
    })
}

/// What a `--seeds` value is when it is a key or a card, not a seed (errata
/// E53 M-l; journey J7 M-5): an mk1 plate, a `[fingerprint/path]xpub` record
/// or `@i=` binding, a bare xpub, an mr1 or md1 string. The kind and the
/// remedy, never the value (errata E47).
fn key_or_card_like(s: &str) -> Option<(&'static str, &'static str)> {
    const KEY: &str = "keys go in `--keys`, and `--seeds` takes ms1 plates or seed words";
    let t = s.trim_start();
    let lower: String = t.chars().take(4).flat_map(char::to_lowercase).collect();
    let binding = t.strip_prefix('@').is_some_and(|r| {
        let digits = r.chars().take_while(char::is_ascii_digit).count();
        digits > 0 && r[digits..].starts_with('=')
    });
    if lower.starts_with("mk1") {
        Some(("an mk1 plate", KEY))
    } else if t.starts_with('[') {
        Some(("a `[fingerprint/path]xpub` record", KEY))
    } else if binding {
        Some(("an `@i=`-bound key", KEY))
    } else if lower.starts_with("xpub") || lower.starts_with("tpub") {
        Some(("an extended public key", KEY))
    } else if lower.starts_with("mr1") || lower.starts_with("md1") {
        Some((
            "an mr1 or md1 card string",
            "a card is given as the verb's card, not in `--seeds`",
        ))
    } else {
        None
    }
}

/// The fewest one-word inputs in a row read as one seed's words joined by
/// commas: BIP-39's shortest phrase (errata E52 R2-9).
const COMMA_JOINED_RUN: usize = 12;

/// Refuses a run of [`COMMA_JOINED_RUN`] or more consecutive inputs that
/// are one word each and each a word of some BIP-39 list (errata E52 R2-9,
/// journey J2 N7): a seed's words joined by commas, which would otherwise
/// be refused one input at a time ("seed 1: … 1 word"). A shorter run keeps
/// that refusal. Names positions only.
fn comma_joined_words(
    inputs: &[&str],
    firsts: &[usize],
    breaks: &BTreeSet<usize>,
) -> Result<(), Error> {
    let one_list_word = |s: &str| {
        let t = tokens(s);
        t.len() == 1
            && !is_ms1(s)
            && SeedLanguage::ALL
                .into_iter()
                .any(|l| match_word(l, &t[0]).is_some())
    };
    let mut start = 0;
    while start < inputs.len() {
        let mut end = start;
        while end < inputs.len() && one_list_word(inputs[end]) {
            end += 1;
        }
        if end - start >= COMMA_JOINED_RUN {
            let (first, last) = (start + 1, end);
            // Some break between two of the run's inputs was the command
            // line's own: the shell split words that were one seed's.
            let argv = (start + 1..end).any(|j| breaks.contains(&firsts[j]));
            return Err(if argv {
                Error::SeedWordsShellSplit { first, last }
            } else {
                Error::SeedWordsCommaJoined { first, last }
            });
        }
        start = end + 1;
    }
    Ok(())
}

/// Reads `--seeds` (spec §5c "Recovery from seeds"): each input is an ms1
/// plate (it starts with `ms1`, either case) or words. Applies
/// `--seed-language`, the passphrases by position, merges seeds whose
/// derived BIP-39 seeds are equal, then refuses more than [`MAX_SEEDS`]
/// seeds, a non-English seed without its consent, and (writer) a 12-word
/// seed without `--accept-12-word`.
pub fn read_seeds(inputs: &[&str], opts: &SeedOptions) -> Result<SeedSet, Error> {
    // A comma-grouped ms1 plate is one input (errata E51 item 11).
    let (joined, firsts) = join_ms1_groups_from(inputs);
    let inputs: Vec<&str> = joined.iter().map(String::as_str).collect();
    let inputs = &inputs[..];
    let count = inputs.len();
    comma_joined_words(inputs, &firsts, &opts.argv_breaks)?;
    let in_range = |flag: &'static str, n: usize| {
        if n == 0 || n > count {
            Err(Error::SeedFlagPosition { flag, n, count })
        } else {
            Ok(())
        }
    };
    for n in opts.seed_language.keys() {
        in_range("--seed-language", *n)?;
    }
    for n in &opts.accept_seed_language {
        in_range("--accept-seed-language", *n)?;
    }
    for n in &opts.accept_12_word {
        in_range("--accept-12-word", *n)?;
    }
    for (i, (k, _)) in opts.passphrases.iter().enumerate() {
        if let PassphraseKey::Position(n) = k {
            in_range(opts.passphrase_flag(i), *n)?;
        }
    }

    // Each input, read.
    // Scrubbed on every way out, an early `?` return included (w1t-seed-prints-error-path).
    let mut prints: Zeroizing<Vec<String>> = Zeroizing::new(Vec::new());
    let mut read = Vec::with_capacity(count);
    for (i, s) in inputs.iter().enumerate() {
        let n = i + 1;
        let forced = opts.seed_language.get(&n).copied();
        if is_ms1(s) {
            let plate = read_ms1(n, s)?;
            let (source, language) = match plate.kind {
                PlateKind::Entropy => (
                    SeedSource::Ms1Entropy {
                        language_given: forced.is_some(),
                    },
                    forced.unwrap_or(SeedLanguage::English),
                ),
                PlateKind::Mnem(l) => {
                    if forced.is_some_and(|f| f != l) {
                        return Err(Error::SeedLanguageOnMnemPlate {
                            n,
                            language: l.token(),
                        });
                    }
                    (SeedSource::Ms1Mnem, l)
                }
            };
            read.push(Input {
                source,
                language,
                entropy: plate.entropy,
            });
        } else {
            if let Some((what, remedy)) = key_or_card_like(s) {
                return Err(Error::SeedIsKey { n, what, remedy });
            }
            read.push(read_words(n, s, forced, &mut prints)?);
        }
    }

    // The passphrases, by position; a letter only when exactly one given
    // seed has it: the inputs of that letter that derive one seed under the
    // passphrase count once, and each gets it (the M10a fold, AB M-4).
    let mut pass: Vec<Option<&Zeroizing<String>>> = vec![None; count];
    for (i, (k, p)) in opts.passphrases.iter().enumerate() {
        let ns: Vec<usize> = match *k {
            PassphraseKey::Position(n) => vec![n],
            PassphraseKey::Letter(l) => {
                let mut groups: Vec<(Seed, Vec<usize>)> = Vec::new();
                for (i, r) in read.iter().enumerate() {
                    if letter_of(&r.entropy) != l {
                        continue;
                    }
                    let s = Seed::from_entropy(r.language, &r.entropy, p)?;
                    match groups.iter_mut().find(|(g, _)| g.same_seed(&s)) {
                        Some((_, ns)) => ns.push(i + 1),
                        None => groups.push((s, vec![i + 1])),
                    }
                }
                if groups.len() != 1 {
                    let flag = opts.passphrase_flag(i);
                    return Err(if flag == "--passphrase" {
                        Error::PassphraseLetter {
                            letter: letter_char(l),
                            count: groups.len(),
                        }
                    } else {
                        Error::PassphraseLetterFlag {
                            flag,
                            letter: letter_char(l),
                            count: groups.len(),
                        }
                    });
                }
                groups.remove(0).1
            }
        };
        for n in ns {
            if pass[n - 1].is_some() {
                return Err(Error::PassphraseTwice(n));
            }
            pass[n - 1] = Some(p);
        }
    }

    // create/upgrade: a `0x00` plate read in English whose entropy equals
    // that of a non-English seed given in the same run (r34 M-5). Only a
    // `--seed-language` other than English overrides it (spec §1a; the M10a
    // fold, AB M-3).
    if opts.mode == SeedMode::Writer {
        for (i, r) in read.iter().enumerate() {
            if !matches!(r.source, SeedSource::Ms1Entropy { .. })
                || r.language != SeedLanguage::English
            {
                continue;
            }
            if let Some(other) = read.iter().find(|o| {
                matches!(o.source, SeedSource::Words | SeedSource::Ms1Mnem)
                    && o.language != SeedLanguage::English
                    && o.entropy[..] == r.entropy[..]
            }) {
                return Err(Error::SeedPlateNotEnglish {
                    n: i + 1,
                    token: other.language.token(),
                });
            }
        }
    }

    // Derive, and merge equal BIP-39 seeds.
    let mut seeds: Vec<Seed> = Vec::new();
    for (i, r) in read.iter().enumerate() {
        let n = i + 1;
        let p = pass[i].map_or("", |p| p.as_str());
        let mut s = Seed::from_entropy(r.language, &r.entropy, p)?;
        if let Some(m) = seeds.iter_mut().find(|m| m.same_seed(&s)) {
            // One seed read in two lists whose entropies differ in letter
            // (the M10a fold, AB M-2).
            if m.letter() != s.letter() {
                return Err(Error::SeedMergeLetters {
                    first: m.position(),
                    n,
                    a: letter_char(m.letter()),
                    b: letter_char(s.letter()),
                });
            }
            m.positions.push(n);
            m.sources.push(r.source);
            continue;
        }
        s.positions = vec![n];
        s.sources = vec![r.source];
        seeds.push(s);
    }
    if seeds.len() > MAX_SEEDS {
        return Err(Error::SeedCount(seeds.len()));
    }

    // Consent for a non-English seed: one flag per seed, either position.
    for s in &seeds {
        if s.language == SeedLanguage::English {
            continue;
        }
        match s
            .positions
            .iter()
            .find(|n| opts.accept_seed_language.contains(n))
        {
            Some(n) => prints.push(consent_warning(*n, s.language)),
            None => {
                return Err(Error::SeedLanguageConsent {
                    n: s.position(),
                    language: s.language.display(),
                });
            }
        }
    }

    // create/upgrade: a 12-word seed needs its flag.
    // Every such seed is named in one refusal (errata E51 "fix-list Minors
    // and Nits", journey J1).
    if opts.mode == SeedMode::Writer {
        let mut refused = Vec::new();
        for s in &seeds {
            match writer_length(s, &opts.accept_12_word) {
                Ok(Some(p)) => prints.push(p),
                Ok(None) => {}
                Err(Error::Seed12Word(n)) => refused.push(n),
                Err(e) => return Err(e),
            }
        }
        match refused.as_slice() {
            [] => {}
            [n] => return Err(Error::Seed12Word(*n)),
            _ => {
                return Err(Error::Seeds12Word {
                    seeds: and_list(&refused),
                    flags: refused
                        .iter()
                        .map(|n| format!("--accept-12-word {n}"))
                        .collect::<Vec<_>>()
                        .join(" "),
                });
            }
        }
    }
    Ok(SeedSet { seeds, prints })
}

/// The uniformity spec §6j J4 (errata E157): `pass` without the line ends
/// at its end, and that without the spaces, tabs and byte-order marks at both
/// ends. A space is U+0009 or a character whose NFKD form is exactly U+0020,
/// judged before NFKD. Neither part is for key derivation: a caller puts the
/// line ends, the rest of `pass`, back after the second.
pub fn passphrase_ends(pass: &str) -> (&str, &str) {
    let mut line = pass;
    while let Some(s) = line.strip_suffix('\n') {
        line = s.strip_suffix('\r').unwrap_or(s);
    }
    let kept = line.trim_matches(|c| {
        matches!(
            c,
            '\t' | ' ' | '\u{a0}' | '\u{2000}'
                ..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
        )
    });
    (line, kept)
}

/// Whether `pass` begins or ends with a character that [`passphrase_ends`]
/// takes off both ends.
pub fn passphrase_has_edge(pass: &str) -> bool {
    let (line, kept) = passphrase_ends(pass);
    kept.len() != line.len()
}

/// The passphrase warning (spec section 18 item 12) for seed `n`'s `value`
/// (after item 2's step 6, before NFKD), without its "warning: ": none for 1
/// to 100 printable ASCII characters (U+0020 to U+007E), else its one line,
/// "is longer than 100 characters" counting Unicode scalar values. It gives the
/// first character outside the limit by its place, and names it only where it
/// is one no one sees: a byte order mark, a line end or a tab.
pub fn passphrase_warning(n: usize, value: &str) -> Option<String> {
    outside_limit_warning(&format!("seed {n}'s passphrase"), value)
}

/// [`passphrase_warning`] for the passphrase `whose` names.
pub fn outside_limit_warning(whose: &str, value: &str) -> Option<String> {
    let long = value.chars().count() > 100;
    let odd = value
        .chars()
        .enumerate()
        .find(|(_, c)| !('\u{20}'..='\u{7e}').contains(c))
        .map(|(at, c)| {
            let unseen = match c {
                '\u{feff}' => " (a byte order mark)",
                '\n' | '\r' => " (a line end)",
                '\t' => " (a tab)",
                _ => "",
            };
            format!(
                "holds a character at place {} that is not printable ASCII{unseen}",
                at + 1
            )
        });
    let why = match (long, odd) {
        (false, None) => return None,
        (true, None) => "is longer than 100 characters".to_owned(),
        (false, Some(odd)) => odd,
        (true, Some(odd)) => format!("is longer than 100 characters and {odd}"),
    };
    Some(format!(
        "{whose} {why}, so it cannot go on a plate or into a new kit (those take 1 to 100 printable ASCII characters); this run uses it all the same"
    ))
}

/// [`passphrase_warning`] for each seed that `--passphrase-stdin` or
/// `--passphrase-file` gave a value, in seed-position order, `<n>` the seed's
/// position. An entry with no flag (`--passphrase`, `create`'s and
/// `upgrade`'s) draws none.
pub fn passphrase_warnings(opts: &SeedOptions, set: &SeedSet) -> Vec<String> {
    let mut due: std::collections::BTreeMap<usize, String> = std::collections::BTreeMap::new();
    for (i, (k, p)) in opts.passphrases.iter().enumerate() {
        if opts.passphrase_flag(i) == "--passphrase" {
            continue;
        }
        let named: Vec<&Seed> = match *k {
            PassphraseKey::Position(n) => set.at_position(n).into_iter().collect(),
            PassphraseKey::Letter(l) => set
                .seeds
                .iter()
                .filter(|s| s.letter() == l && s.passphrase.as_str() == p.as_str())
                .collect(),
        };
        for s in named {
            if let Some(w) = passphrase_warning(s.position(), p) {
                due.insert(s.position(), w);
            }
        }
    }
    due.into_values().collect()
}

/// Items as "1", "1 and 2", "1, 2 and 3".
pub fn and_list<T: ToString>(v: &[T]) -> String {
    let s: Vec<String> = v.iter().map(ToString::to_string).collect();
    match s.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// The writer's length rule for one seed (spec §5c L2896): a 12-word seed
/// needs `--accept-12-word <n>` at one of its positions, and then returns the
/// print; a derived child (`--hot-child`, whose word 1 is random) needs no
/// flag.
pub fn writer_length(
    seed: &Seed,
    accept_12_word: &BTreeSet<usize>,
) -> Result<Option<String>, Error> {
    if seed.child_of().is_some() || seed.word_count() != 12 {
        return Ok(None);
    }
    match seed.positions.iter().find(|n| accept_12_word.contains(n)) {
        Some(n) => Ok(Some(twelve_word_print(*n))),
        None => Err(Error::Seed12Word(seed.position())),
    }
}

/// What `valid in <lists>, one sentence` prints (spec §5c L2845).
pub fn one_sentence_print(n: usize, lists: &[SeedLanguage]) -> String {
    format!(
        "seed {n}: valid in {}, one sentence: the seed is the same",
        list_names(lists)
    )
}

/// A letter from entropy: its top 4 bits (spec §5c "Seed letter").
pub fn letter_of(entropy: &[u8]) -> u8 {
    entropy.first().map_or(0, |b| b >> 4)
}

/// The first and last English words of a letter's block (spec §5c table).
pub fn block_bounds(letter: u8) -> (&'static str, &'static str) {
    let en = SeedLanguage::English.words();
    let l = usize::from(letter & 0x0f);
    (en[l * 128], en[l * 128 + 127])
}

/// The block table every kit note carries (spec §5c: "every kit note carries
/// the table"), one line per letter, `A: abandon … avocado`.
pub fn block_table() -> Vec<String> {
    (0u8..16)
        .map(|l| {
            let (a, b) = block_bounds(l);
            format!("{}: {a} … {b}", letter_char(l))
        })
        .collect()
}

/// The letter line printed beside a seed (spec §5c): for an English seed
/// "letter I: word 1 `moon`, block `length` … `morning`"; for another
/// language "letter I: word 1 \<word\>, indexes 1024–1151 of the \<language\>
/// list", then the block's 128 words in that list.
pub fn letter_lines(seed: &Seed) -> Vec<String> {
    let l = seed.letter();
    let c = letter_char(l);
    if seed.language == SeedLanguage::English {
        let (a, b) = block_bounds(l);
        vec![format!(
            "letter {c}: word 1 `{}`, block `{a}` … `{b}`",
            seed.word1()
        )]
    } else {
        let lo = usize::from(l) * 128;
        vec![
            format!(
                "letter {c}: word 1 {}, indexes {lo}–{} of the {} list",
                seed.word1(),
                lo + 127,
                seed.language.display()
            ),
            seed.block_words().join(" "),
        ]
    }
}

/// The consent warning (spec §1a L1099), printed with
/// `--accept-seed-language <n>` and in the notes of every kit holding the
/// seed.
pub fn consent_warning(n: usize, language: SeedLanguage) -> String {
    let l = language.display();
    format!(
        "seed {n} is a {l} BIP-39 phrase: some signers take English words only (Trezor, Jade \
and SeedSigner, and the Sparrow wallet), so check that the signer for its seat takes {l} words \
before relying on it; Electrum imports a BIP-39 phrase in any language (it shows 'Unknown \
BIP39 wordlist' and derives the seed correctly), so it can load this seed on an offline \
machine and give its account key to a signer that takes one, or to Bitcoin Core for §7a's \
sweep; Electrum does not sign a miniscript policy; never type the English words of the same \
entropy: they are another seed, with other keys"
    )
}

/// What `--accept-12-word <n>` prints (spec §5c).
pub fn twelve_word_print(n: usize) -> String {
    format!(
        "seed {n}: only for a seed whose word 1 came at random; a chosen word 1 leaves 117 \
random bits: make a 24-word seed instead"
    )
}

/// The kit note for a `0x00` plate kept with `--seed-language` (spec §1a
/// L1070), naming the plate by the seed's `letter` (spec PR 38, r144 M-3).
/// `PLATE` and `N` stay placeholders: the heir's run numbers its own
/// inputs (*default*); in capitals, as every printed placeholder one value
/// fills (errata E51 "fix-list Minors and Nits", review rc-N-3).
pub fn seed_language_kit_note(letter: u8, language: SeedLanguage) -> String {
    format!(
        "give the plate of letter {} as `--seeds - --seed-language N={} \
--accept-seed-language N` (at its seeds prompt, PLATE), N being its position in `--seeds`; without `--seed-language` `mr` \
derives another seed",
        letter_char(letter),
        language.token()
    )
}

/// One reading in another list that matches a seat (spec §1a L3159-3168).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageMatch {
    /// The seed's input position.
    pub seed: usize,
    /// The stored seat whose fingerprint it has.
    pub seat: u8,
    /// The list that reads it so.
    pub language: SeedLanguage,
}

impl LanguageMatch {
    /// The hint (spec §1a): "seed \<n\> matches seat \<i\> when read as
    /// \<language\>: rerun with `--seed-language <n>=<language>
    /// --accept-seed-language <n>`".
    pub fn hint(&self) -> String {
        let n = self.seed;
        format!(
            "seed {n} matches seat {} when read as {}: rerun with \
`--seed-language {n}={} --accept-seed-language {n}`",
            self.seat,
            self.language.display(),
            self.language.token()
        )
    }
}

/// The recovery search (spec §1a L3159-3168): for each `0x00` plate given
/// without `--seed-language` whose English master fingerprint no seat has,
/// when some seat's fingerprint is known (`00000000` is no known
/// fingerprint), its readings in the nine other lists that have a seat's
/// fingerprint. Each such seed costs nine BIP-39 seed derivations; a seed
/// whose English reading has a seat's fingerprint, typed words, a `0x02`
/// plate and a plate given `--seed-language` (english included) are never
/// searched. Only the language's name is reported, never a word.
pub fn language_matches(
    set: &SeedSet,
    seat_fingerprints: &[(u8, Fingerprint)],
) -> Vec<LanguageMatch> {
    let mut out = Vec::new();
    let known: Vec<(u8, Fingerprint)> = seat_fingerprints
        .iter()
        .copied()
        .filter(|(_, fp)| *fp != Fingerprint::from([0u8; 4]))
        .collect();
    if known.is_empty() {
        return out;
    }
    for s in &set.seeds {
        let Some(k) = s.sources.iter().position(|src| {
            *src == SeedSource::Ms1Entropy {
                language_given: false,
            }
        }) else {
            continue;
        };
        if s.language != SeedLanguage::English || known.iter().any(|(_, fp)| *fp == s.fingerprint) {
            continue;
        }
        let n = s.positions[k];
        let others: Vec<(SeedLanguage, Fingerprint)> = SeedLanguage::ALL[1..]
            .iter()
            .filter_map(|l| s.in_language(*l).ok().map(|o| (*l, o.fingerprint)))
            .collect();
        for (i, fp) in &known {
            for (l, ofp) in &others {
                let m = LanguageMatch {
                    seed: n,
                    seat: *i,
                    language: *l,
                };
                if ofp == fp && !out.contains(&m) {
                    out.push(m);
                }
            }
        }
    }
    out
}

/// The recovery hint (spec §1a L1077): [`language_matches`]' lines. Never a
/// seating.
pub fn language_hints(set: &SeedSet, seat_fingerprints: &[(u8, Fingerprint)]) -> Vec<String> {
    language_matches(set, seat_fingerprints)
        .iter()
        .map(LanguageMatch::hint)
        .collect()
}

/// Levenshtein distance, for the nearest words of a `--word1` refusal.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(ca != *cb))
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// `--word1 @j=<word>` (spec §5c): the letter of an English word 1, or a
/// refusal naming the nearest words in the list (up to three at the least
/// edit distance, in list order; *default*).
pub fn word1_letter(j: u32, word: &str) -> Result<u8, Error> {
    let w: Zeroizing<String> =
        Zeroizing::new(word.trim().nfkd().flat_map(char::to_lowercase).collect());
    let en = SeedLanguage::English.words();
    if let Some(i) = word_index(SeedLanguage::English).exact.get(w.as_str()) {
        return Ok((*i / 128) as u8);
    }
    let best = en.iter().map(|x| distance(&w, x)).min().unwrap_or(0);
    let nearest: Vec<&str> = en
        .iter()
        .filter(|x| distance(&w, x) == best)
        .take(3)
        .copied()
        .collect();
    Err(Error::Word1NotInList {
        j,
        nearest: nearest.join(", "),
    })
}

/// `--word1 @j=<word>` checked against `--seat-map`'s letter for the same
/// seat and against the letter of a given seed `(n, letter)` that fills it
/// (spec §5c); returns the letter.
pub fn check_word1(
    j: u32,
    word: &str,
    seat_map: Option<u8>,
    seed: Option<(usize, u8)>,
) -> Result<u8, Error> {
    let l = word1_letter(j, word)?;
    if let Some(m) = seat_map.filter(|m| *m != l) {
        return Err(Error::Word1Disagrees {
            j,
            stored: None,
            at: None,
            word1: letter_char(l),
            other: "`--seat-map`".into(),
            letter: letter_char(m),
        });
    }
    if let Some((n, s)) = seed.filter(|(_, s)| *s != l) {
        return Err(Error::Word1Disagrees {
            j,
            stored: None,
            at: None,
            word1: letter_char(l),
            other: format!("seed {n}"),
            letter: letter_char(s),
        });
    }
    Ok(l)
}

/// A root's letter mask from its entropy (spec §5c *Root mode*, the letter
/// mask): entropy bits 4–18 as a 15-bit integer, letter B its top bit.
pub fn mask_of(entropy: &[u8]) -> u16 {
    let b = |i: usize| u16::from(entropy.get(i).copied().unwrap_or(0));
    ((b(0) & 0x0f) << 11) | (b(1) << 3) | (b(2) >> 5)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Errata E157: every vector of the uniformity spec §6j J4, by whether
    /// the passphrase has an edge and what is left of it without the line
    /// ends at its end and the characters at both ends.
    #[test]
    fn passphrase_ends_vectors() {
        for (pass, edge, kept) in [
            ("TREZOR", false, "TREZOR"),
            ("TREZOR ", true, "TREZOR"),
            (" TREZOR", true, "TREZOR"),
            ("\tTREZOR\t", true, "TREZOR"),
            ("\u{feff} TREZOR", true, "TREZOR"),
            ("TREZOR\u{feff}", true, "TREZOR"),
            (" \u{3000}\u{a0}TREZOR\u{2009} ", true, "TREZOR"),
            ("a b", false, "a b"),
            (" a  b ", true, "a  b"),
            ("\u{b4}TREZOR", false, "\u{b4}TREZOR"),
            ("\u{200b}TREZOR", false, "\u{200b}TREZOR"),
            ("TREZOR\n", false, "TREZOR"),
            ("TREZOR \n", true, "TREZOR"),
            ("TREZOR \r\n", true, "TREZOR"),
            ("TREZOR \r", false, "TREZOR \r"),
            ("", false, ""),
            ("\n", false, ""),
            ("   ", true, ""),
            (" \n", true, ""),
            ("\u{feff}", true, ""),
        ] {
            assert_eq!(passphrase_ends(pass).1, kept, "{pass:?}");
            assert_eq!(passphrase_has_edge(pass), edge, "{pass:?}");
            // The line ends set aside are the rest of `pass`.
            let line = passphrase_ends(pass).0;
            assert!(pass.starts_with(line), "{pass:?}");
            assert!(
                pass[line.len()..].chars().all(|c| c == '\r' || c == '\n'),
                "{pass:?}"
            );
        }
    }
}
