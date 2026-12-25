//! A brought seed's typed input (spec §8.2; also the typed plate of §11.2
//! step 3): 12 or 24 English words or one ms1 string; the refusals' texts
//! (ST-BR-02 to ST-BR-05). Nothing typed is echoed in a refusal.

use mr_codec::seeds::{SeedLanguage, match_word};
use zeroize::Zeroizing;

/// Why typed input is not a brought seed.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// ST-BR-02: the 1-based position of the first word not in the list.
    Word(usize),
    /// ST-BR-11: the 1-based position of the first word whose 3 letters
    /// begin more than one list word (E-SIT-51).
    Ambiguous(usize),
    /// ST-BR-03: the count of words given.
    Count(usize),
    /// ST-BR-04: the checksum fails.
    Checksum,
    /// ST-BR-05: an ms1 string that is no 16- or 32-byte `entr` secret.
    Ms1,
    /// An ms1 string of a version or a kind this release does not read: the
    /// version rule's text.
    Unread(String),
}

impl Refusal {
    /// The text printed (ST-BR-02 to ST-BR-05).
    pub fn text(&self) -> String {
        match self {
            Refusal::Word(n) => format!(
                "word {n} is not a word of the BIP-39 English list (mr-sitting reads English seeds only): type the seed again"
            ),
            Refusal::Ambiguous(n) => format!(
                "word {n} is the start of more than one word of the BIP-39 English list: give at least its first 4 letters: type the seed again"
            ),
            Refusal::Count(n) => {
                format!("a seed has 12 or 24 words; this has {n}: type the seed again")
            }
            Refusal::Checksum => {
                "the words' checksum fails: a word is mistyped or out of order: type the seed again"
                    .to_owned()
            }
            Refusal::Ms1 => {
                "this ms1 string does not read as a 12- or 24-word seed: type it again".to_owned()
            }
            Refusal::Unread(t) => t.clone(),
        }
    }

    /// ST-PL-20's `<reason>` (E-SIT-55); `want` the plate's word count.
    pub fn plate_reason(&self, want: usize) -> String {
        match self {
            Refusal::Word(n) => format!("word {n} is not a word of the BIP-39 English list"),
            Refusal::Ambiguous(n) => format!(
                "word {n} is the start of more than one BIP-39 English word: give at least its first 4 letters"
            ),
            Refusal::Count(n) => format!("it has {n} words; this plate has {want}"),
            Refusal::Checksum => {
                "the words' checksum fails: a word is mistyped, or two are swapped".to_owned()
            }
            Refusal::Ms1 => {
                "the ms1 string does not read as a seed: a character is mistyped".to_owned()
            }
            Refusal::Unread(t) => t.clone(),
        }
    }
}

/// A typed word read by its letters (E-SIT-51): 4 letters or more, the list
/// word whose first 4 letters are its first 4 (BIP-39 makes them unique);
/// exactly 3, the list word of those letters, else the one word they begin.
/// `Ok(None)`: no list word; `Err(())`: 3 letters that begin several.
pub fn read_word(typed: &str) -> Result<Option<&'static str>, ()> {
    let list = SeedLanguage::English.words();
    // `match_word` reads an exact word (NFKD) or a 4-letter prefix.
    if let Some(i) = match_word(SeedLanguage::English, typed) {
        return Ok(Some(list[usize::from(i)]));
    }
    let chars: Vec<char> = typed.chars().collect();
    if chars.len() > 4 {
        let head: String = chars[..4].iter().collect();
        return Ok(match_word(SeedLanguage::English, &head).map(|i| list[usize::from(i)]));
    }
    if chars.len() == 3 {
        let mut found = list.iter().filter(|w| w.starts_with(typed));
        return match (found.next(), found.next()) {
            (Some(w), None) => Ok(Some(w)),
            (Some(_), Some(_)) => Err(()),
            _ => Ok(None),
        };
    }
    Ok(None)
}

/// The entropy (16 or 32 bytes) of typed words (ASCII case folded, NFKD,
/// any whitespace between) or one ms1 string.
pub fn parse(text: &str) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    parse_sized(text, &[12, 24])
}

/// As [`parse`], for a seed that a recovery reads back: every BIP-39 length,
/// as `mr` reads them (12, 15, 18, 21 or 24 words).
pub(crate) fn parse_plate(text: &str) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    parse_sized(text, &[12, 15, 18, 21, 24])
}

fn parse_sized(text: &str, words_read: &[usize]) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    let flat = Zeroizing::new(text.split_whitespace().collect::<Vec<_>>().join(" "));
    if mr_codec::seeds::is_ms1(&flat) {
        let set =
            mr_codec::seeds::read_seeds(&[flat.as_str()], &mr_codec::seeds::SeedOptions::default())
                .map_err(|e| match e {
                    mr_codec::Error::SeedMs1Unread { reason, .. } => Refusal::Unread(reason),
                    share @ (mr_codec::Error::SeedMs1Share(_)
                    | mr_codec::Error::SeedMs1SecretShare { .. }) => {
                        let text = share.to_string();
                        Refusal::Unread(text.strip_prefix("seed 1: ").unwrap_or(&text).to_owned())
                    }
                    _ => Refusal::Ms1,
                })?;
        let words = set.seeds.first().ok_or(Refusal::Ms1)?.words_text();
        let e = mr_codec::root::words_entropy(&words).ok_or(Refusal::Ms1)?;
        // 4 bytes of entropy for each 3 words.
        return if words_read.contains(&(e.len() / 4 * 3)) {
            Ok(e)
        } else {
            Err(Refusal::Ms1)
        };
    }
    let folded = Zeroizing::new(flat.to_ascii_lowercase());
    let typed: Vec<&str> = folded.split(' ').filter(|w| !w.is_empty()).collect();
    // The list words read, in a buffer that is zeroed on drop.
    let mut full = Zeroizing::new(String::new());
    for (i, w) in typed.iter().enumerate() {
        match read_word(w) {
            Ok(Some(word)) => {
                if i > 0 {
                    full.push(' ');
                }
                full.push_str(word);
            }
            Ok(None) => return Err(Refusal::Word(i + 1)),
            Err(()) => return Err(Refusal::Ambiguous(i + 1)),
        }
    }
    if !words_read.contains(&typed.len()) {
        return Err(Refusal::Count(typed.len()));
    }
    mr_codec::root::words_entropy(&full).ok_or(Refusal::Checksum)
}

/// Hex-output scanners transport the QR's bytes through a keyboard without
/// sending terminal control characters. Preserve the ordinary seed grammar.
pub(crate) fn scanner_text(line: Zeroizing<String>) -> Zeroizing<String> {
    let bytes = line.trim().as_bytes();
    if !matches!(bytes.len(), 32 | 64) || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return line;
    }
    let digit = |b: u8| {
        if b.is_ascii_digit() {
            b - b'0'
        } else {
            b.to_ascii_lowercase() - b'a' + 10
        }
    };
    let entropy = Zeroizing::new(
        bytes
            .chunks_exact(2)
            .map(|c| digit(c[0]) * 16 + digit(c[1]))
            .collect::<Vec<_>>(),
    );
    Zeroizing::new(mr_codec::root::entropy_plate_string(&entropy).expect("validated seed length"))
}

/// The letter of a seed: the top 4 bits of its entropy (Q1), `A` to `P`.
pub fn letter_of(entropy: &[u8]) -> char {
    char::from(b'A' + (entropy[0] >> 4))
}

#[cfg(test)]
mod tests {
    use super::{Refusal, parse, read_word};

    #[test]
    fn compact_hex_preserves_binary_entropy_at_both_seed_lengths() {
        use zeroize::Zeroizing;
        for len in [16, 32] {
            let bytes: Vec<_> = (0..len).map(|n| (n * 17) as u8).collect();
            let hex = bytes.iter().fold(String::new(), |mut s, b| {
                use std::fmt::Write;
                let _ = write!(s, "{b:02X}");
                s
            });
            let text = super::scanner_text(Zeroizing::new(hex));
            assert_eq!(&*parse(&text).unwrap(), &bytes);
        }
        for line in ["1234", "abcd ef01", "not a code"] {
            assert_eq!(
                super::scanner_text(Zeroizing::new(line.into())).as_str(),
                line
            );
        }
    }

    /// E-SIT-51: a word by its first 4 letters (letters after the 4th not
    /// read), by 3 letters when they are a word or begin exactly one; 3
    /// letters that begin several are ambiguous; fewer than 3 are no word.
    #[test]
    fn ms_walk_read_word() {
        assert_eq!(read_word("abandon"), Ok(Some("abandon")));
        assert_eq!(read_word("aban"), Ok(Some("abandon")));
        assert_eq!(read_word("abandpn"), Ok(Some("abandon")));
        assert_eq!(read_word("abnadon"), Ok(None));
        assert_eq!(read_word("act"), Ok(Some("act")));
        assert_eq!(read_word("loy"), Ok(Some("loyal")));
        assert_eq!(read_word("cas"), Err(()));
        assert_eq!(read_word("ab"), Ok(None));
        assert_eq!(read_word("acts"), Ok(None));
        // In a seed: the first word that reads as none is named.
        let w = "cas dog negative stem include loyal police swim lyrics unfair stuff topple sample teach tattoo audit mystery resource napkin chair major reveal suspect swear";
        assert_eq!(parse(w), Err(Refusal::Ambiguous(1)));
        assert_eq!(
            parse(&w.replacen("cas", "cash", 1).replacen("loyal", "lo", 1)),
            Err(Refusal::Word(6))
        );
    }
}

#[test]
fn brought_share_guidance() {
    let shares = ms_codec::encode_shares(
        ms_codec::Tag::ENTR,
        ms_codec::Threshold::new(2).unwrap(),
        3,
        &ms_codec::Payload::Entr(vec![7; 16]),
    )
    .unwrap();
    let secret = ms_codec::codex32::Codex32String::from_seed(
        "ms",
        2,
        "entr",
        ms_codec::codex32::Fe::S,
        &[0; 17],
    )
    .unwrap()
    .to_string();
    for (entry, reason) in [
        (shares[0].as_str(), "one share"),
        (secret.as_str(), "secret share"),
    ] {
        let e = parse(entry).unwrap_err();
        for text in [e.text(), e.plate_reason(12)] {
            assert!(text.contains(reason) && text.contains("ms combine"));
            assert!(!text.contains(entry) && !text.contains("mistyped"));
        }
    }
}
