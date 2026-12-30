//! Entropy sources of a drawn seed (spec §9): coins, dice (hand-checkable and
//! hashed), pills, and the refusals every source shares (§9.5).

use mr_codec::bip85::PUBLISHED_TEST_TAILS;
use mr_codec::root::Source;
use zeroize::Zeroizing;

/// The bits of a drawn seed after its letter's four.
pub const DRAWN_BITS: usize = 252;

/// How a drawn seed's random bits are drawn (§8.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// `1`: dice, hand-checkable (the default).
    DiceHand,
    /// `2`: dice, hashed.
    DiceHashed,
    /// `3`: coin flips.
    Coins,
    /// `4`: Entropia pills.
    Pills,
}

/// What a holder draws with (E-SIT-88): draws of one kind can repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawKind {
    /// Coin flips.
    Coins,
    /// Dice rolls, whichever dice method takes them.
    Dice,
    /// Entropia pills' words.
    Pills,
}

/// The draws typed as `input`, one number each: a flip 0 or 1, a roll 1 to 6,
/// a pill its word's place in the BIP-39 English list; anything else is left
/// out.
pub fn symbols(kind: DrawKind, input: &str) -> Zeroizing<Vec<u16>> {
    use mr_codec::seeds::{SeedLanguage, match_word};
    // Sized once: it never reallocates.
    let mut out = Zeroizing::new(Vec::with_capacity(input.len()));
    match kind {
        DrawKind::Coins => out.extend(input.chars().filter_map(|c| match c {
            'H' | 'h' | '1' => Some(1),
            'T' | 't' | '0' => Some(0),
            _ => None,
        })),
        DrawKind::Dice => out.extend(
            input
                .chars()
                .filter(|c| ('1'..='6').contains(c))
                .filter_map(|c| c.to_digit(10).and_then(|d| u16::try_from(d).ok())),
        ),
        DrawKind::Pills => out.extend(
            input
                .split_whitespace()
                .filter_map(|w| match_word(SeedLanguage::English, w)),
        ),
    }
    out
}

/// How many draws in a row two honest draws never share: 30 rolls, 64 flips,
/// 8 pills (a chance below 1 in 10^14 for the longest draws a prompt asks).
fn repeat_len(kind: DrawKind) -> usize {
    match kind {
        DrawKind::Coins => 64,
        DrawKind::Dice => 30,
        DrawKind::Pills => 8,
    }
}

/// The longest run of draws `a` and `b` share, at any place in each, when it
/// is one that two honest draws never share ([`repeat_len`], or all of the
/// shorter one's when it has fewer).
pub fn repeats(kind: DrawKind, a: &[u16], b: &[u16]) -> Option<usize> {
    let need = repeat_len(kind).min(a.len()).min(b.len());
    if need == 0 {
        return None;
    }
    let mut best = 0;
    let mut row = Zeroizing::new(vec![0usize; b.len() + 1]);
    for x in a {
        // Right to left, so `row[j]` is still the row above's.
        for j in (0..b.len()).rev() {
            row[j + 1] = if *x == b[j] { row[j] + 1 } else { 0 };
            best = best.max(row[j + 1]);
        }
    }
    (best >= need).then_some(best)
}

/// One owner's draws of the sitting (E-SIT-88).
pub struct UsedDraws {
    /// Whose they are, as ST-D-19 names it.
    pub owner: String,
    /// Their kind.
    pub kind: DrawKind,
    /// The draws ([`symbols`]).
    pub symbols: Zeroizing<Vec<u16>>,
}

/// Why a source's input is not taken (the session shows the prompt again).
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing but white space: the prompt again, no text.
    Empty,
    /// ST-D-16: the 1-based place of a character that is not allowed, and
    /// the source's word (`coins` or `dice`).
    Char(&'static str, usize),
    /// ST-D-12 (coins): the count of flips given.
    Count(usize),
    /// ST-D-14: flips wanted (7 or 3) and given.
    Flips(usize, usize),
    /// ST-D-07: rolls given, the bits they make.
    DiceFew(usize, usize),
    /// ST-D-08: the roll that reached the bits, the rolls given.
    DiceMany(usize, usize),
    /// ST-D-10: the rolls given.
    DiceMin(usize),
    /// Pills: the draws given (Q7's count text).
    PillsCount(usize),
    /// Pills: the 1-based draw that is not a word (Q7's word text).
    PillsWord(usize),
    /// Q9's text: every bit alike.
    NotMixed,
    /// ST-D-17: a published test vector's draws.
    Published,
    /// ST-D-19: the kind, how many in a row, and whose draws they repeat.
    Used(DrawKind, usize, String),
    /// ST-D-20: the draws of a practice.
    Practice,
    /// The plates password's ST-D-07 (§T19.6): rolls given, the bits they make,
    /// the bits needed.
    PwDiceFew(usize, usize, usize),
    /// The plates password's ST-D-08: the roll that reached the bits, the rolls
    /// given, the bits needed.
    PwDiceMany(usize, usize, usize),
    /// The plates password's ST-D-10: the rolls needed, the rolls given.
    PwDiceMin(usize, usize),
    /// The plates password's pills count refusal: the draws wanted and given.
    PwPillsCount(usize, usize),
}

impl Refusal {
    /// The text the session prints; `None` for an empty input.
    pub fn text(&self) -> Option<String> {
        Some(match self {
            Refusal::Empty => return None,
            Refusal::Char(what, n) => {
                let ok = if *what == "coins" { "H or T" } else { "a digit 1 to 6" };
                format!("{what}: character {n} is not {ok}: type them again")
            }
            Refusal::Count(n) => format!("coins: give exactly 252 flips (H/T), you gave {n}"),
            Refusal::Flips(want, n) => {
                format!("coins: give exactly {want} flips (H/T), you gave {n}")
            }
            Refusal::DiceFew(n, b) => format!(
                "dice: {n} rolls make {b} of the {DRAWN_BITS} bits needed: type them again with more rolls"
            ),
            Refusal::DiceMany(k, n) => format!(
                "dice: roll {k} reached the {DRAWN_BITS} bits needed, but {n} rolls were given: rolls after roll {k} do not count; type them again"
            ),
            Refusal::DiceMin(n) => format!("dice: at least 98 rolls, you gave {n}"),
            Refusal::PillsCount(n) => format!("pills: give exactly 22 draws, you gave {n}"),
            Refusal::PillsWord(n) => {
                format!("pills: draw {n} is not a word of the BIP-39 English list")
            }
            Refusal::NotMixed => mr_codec::Error::RootDrawsNotMixed.to_string(),
            Refusal::PwDiceFew(n, b, need) => format!(
                "dice: {n} rolls make {b} of the {need} bits needed: type them again with more rolls"
            ),
            Refusal::PwDiceMany(k, n, need) => format!(
                "dice: roll {k} reached the {need} bits needed, but {n} rolls were given: rolls after roll {k} do not count; type them again"
            ),
            Refusal::PwDiceMin(m, n) => format!("dice: at least {m} rolls, you gave {n}"),
            Refusal::PwPillsCount(want, n) => format!("pills: give exactly {want} draws, you gave {n}"),
            Refusal::Used(kind, n, owner) => {
                let what = match kind {
                    DrawKind::Coins => "flips",
                    DrawKind::Dice => "rolls",
                    DrawKind::Pills => "pills",
                };
                format!(
                    "{n} of these {what} in a row were already used for {owner}: whoever finds one of the two could work out the other. Make new {what}"
                )
            }
            Refusal::Practice => "these are draws that a practice fills in: they are published, so anyone can make what is made from them. Make new draws, for this sitting only".to_owned(),
            Refusal::Published => "these draws are a published test vector's: the seed's words are guessable from the spec; draw again".to_owned(),
        })
    }
}

/// The non-white-space characters of `input`.
fn chars(input: &str) -> Zeroizing<Vec<char>> {
    Zeroizing::new(input.chars().filter(|c| !c.is_whitespace()).collect())
}

/// Coin flips of `want` bits (`H`/`1` = 1, `T`/`0` = 0, case folded), or
/// the refusal; `Count` for the 252 of a whole drawn seed, `Flips` for the
/// pills' 7 and 3.
fn flips(input: &str, want: usize) -> Result<Zeroizing<Vec<bool>>, Refusal> {
    let c = chars(input);
    if c.is_empty() {
        return Err(Refusal::Empty);
    }
    if let Some(i) = c.iter().position(|c| !"HhTt10".contains(*c)) {
        return Err(Refusal::Char("coins", i + 1));
    }
    if c.len() != want {
        return Err(if want == DRAWN_BITS {
            Refusal::Count(c.len())
        } else {
            Refusal::Flips(want, c.len())
        });
    }
    Ok(Zeroizing::new(
        c.iter().map(|c| matches!(c, 'H' | 'h' | '1')).collect(),
    ))
}

/// A drawn seed's entropy from its 252 `bits`, after §9.5's checks.
fn finish(
    letter: u8,
    bits: &[bool],
    source: Source,
    typed: &str,
) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    if bits.iter().all(|b| *b == bits[0]) {
        return Err(Refusal::NotMixed);
    }
    let e = entropy(letter, bits);
    published(&e, source, typed)?;
    Ok(e)
}

fn bit_string(bits: &[bool]) -> Zeroizing<String> {
    Zeroizing::new(bits.iter().map(|b| if *b { '1' } else { '0' }).collect())
}

/// A drawn seed's entropy: the letter's four bits, then the 252 bits of
/// `coins` (§9.1).
pub fn drawn_coins(letter: u8, coins: &str) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    let bits = flips(coins, DRAWN_BITS)?;
    finish(letter, &bits, Source::Coins, &bit_string(&bits))
}

/// Dice, hand-checkable (§9.2): each roll's bits until 252.
pub fn drawn_dice_hand(letter: u8, rolls: &str) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    let c = chars(rolls);
    if c.is_empty() {
        return Err(Refusal::Empty);
    }
    if let Some(i) = c.iter().position(|c| !('1'..='6').contains(c)) {
        return Err(Refusal::Char("dice", i + 1));
    }
    let mut bits: Zeroizing<Vec<bool>> = Zeroizing::new(Vec::new());
    let mut reached = None;
    for (i, c) in c.iter().enumerate() {
        match c {
            '1' => bits.extend([false, false]),
            '2' => bits.extend([false, true]),
            '3' => bits.extend([true, false]),
            '4' => bits.extend([true, true]),
            '5' => bits.push(false),
            _ => bits.push(true),
        }
        if bits.len() >= DRAWN_BITS {
            reached = Some(i + 1);
            break;
        }
    }
    let Some(k) = reached else {
        return Err(Refusal::DiceFew(c.len(), bits.len()));
    };
    if c.len() > k {
        return Err(Refusal::DiceMany(k, c.len()));
    }
    if c.iter().all(|d| *d == c[0]) {
        return Err(Refusal::NotMixed);
    }
    bits.truncate(DRAWN_BITS);
    finish(letter, &bits, Source::Coins, &bit_string(&bits))
}

/// Dice, hashed (§9.3): the first 252 bits of SHA-256 of the rolls as
/// ASCII digits; at least 98 rolls.
pub fn drawn_dice_hashed(letter: u8, rolls: &str) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    use sha2::{Digest, Sha256};
    let c = chars(rolls);
    if c.is_empty() {
        return Err(Refusal::Empty);
    }
    if let Some(i) = c.iter().position(|c| !('1'..='6').contains(c)) {
        return Err(Refusal::Char("dice", i + 1));
    }
    if c.len() < 98 {
        return Err(Refusal::DiceMin(c.len()));
    }
    if c.iter().all(|d| *d == c[0]) {
        return Err(Refusal::NotMixed);
    }
    let digits: Zeroizing<String> = Zeroizing::new(c.iter().collect());
    let h: Zeroizing<[u8; 32]> = Zeroizing::new(Sha256::digest(digits.as_bytes()).into());
    let bits: Zeroizing<Vec<bool>> = Zeroizing::new(
        (0..DRAWN_BITS)
            .map(|i| h[i / 8] & (0x80 >> (i % 8)) != 0)
            .collect(),
    );
    finish(letter, &bits, Source::Dice, &digits)
}

/// Pills, the 7 or 3 coin flips (ST-D-13a, ST-D-13c).
pub fn pill_flips(input: &str, want: usize) -> Result<Zeroizing<Vec<bool>>, Refusal> {
    flips(input, want)
}

/// Pills, the 22 words (ST-D-13b): each word's 11 bits.
pub fn pill_words(input: &str) -> Result<Zeroizing<Vec<bool>>, Refusal> {
    use mr_codec::seeds::{SeedLanguage, match_word};
    let draws: Vec<&str> = input.split_whitespace().collect();
    if draws.is_empty() {
        return Err(Refusal::Empty);
    }
    if draws.len() != 22 {
        return Err(Refusal::PillsCount(draws.len()));
    }
    let mut ix = Zeroizing::new(Vec::with_capacity(22));
    for (i, w) in draws.iter().enumerate() {
        ix.push(match_word(SeedLanguage::English, w).ok_or(Refusal::PillsWord(i + 1))?);
    }
    if ix.iter().all(|x| *x == ix[0]) {
        return Err(Refusal::NotMixed);
    }
    Ok(Zeroizing::new(
        ix.iter()
            .flat_map(|x| (0..11).rev().map(move |b| (x >> b) & 1 == 1))
            .collect(),
    ))
}

/// Pills (§9.4): 7 flips, 22 words of 11 bits, 3 flips.
pub fn drawn_pills(
    letter: u8,
    first: &[bool],
    words: &[bool],
    last: &[bool],
) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    let bits: Zeroizing<Vec<bool>> =
        Zeroizing::new(first.iter().chain(words).chain(last).copied().collect());
    finish(letter, &bits, Source::Coins, &bit_string(&bits))
}

/// `letter`'s four bits then `bits`, in 32 bytes.
fn entropy(letter: u8, bits: &[bool]) -> Zeroizing<Vec<u8>> {
    let mut e = Zeroizing::new(vec![0u8; 32]);
    for i in 0..4 {
        if letter & (8 >> i) != 0 {
            e[0] |= 0x80 >> i;
        }
    }
    for (i, b) in bits.iter().enumerate() {
        if *b {
            let j = 4 + i;
            e[j / 8] |= 0x80 >> (j % 8);
        }
    }
    e
}

/// §9.5: the typed input, or the entropy's bits 19-255, is in
/// `PUBLISHED_TEST_TAILS`. `typed` is the input in `canonical` form (coins
/// as `1`/`0`).
fn published(e: &[u8], source: Source, typed: &str) -> Result<(), Refusal> {
    let tail = tail_hex(e);
    let hit = PUBLISHED_TEST_TAILS.iter().any(|p| {
        *p.tail == **tail
            || p.input.is_some_and(|(s, i)| {
                let canon: String = i
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .map(|c| match c {
                        'H' => '1',
                        'T' => '0',
                        c => c,
                    })
                    .collect();
                s == source && canon == typed
            })
    });
    if hit { Err(Refusal::Published) } else { Ok(()) }
}

/// Entropy bits 19-255 as 60 hex digits, the form the list holds.
fn tail_hex(e: &[u8]) -> Zeroizing<String> {
    let mut v = Zeroizing::new([0u8; 30]);
    for i in 0..237usize {
        let from = 19 + i;
        if e[from / 8] & (0x80 >> (from % 8)) != 0 {
            let j = 3 + i;
            v[j / 8] |= 0x80 >> (j % 8);
        }
    }
    let mut s = Zeroizing::new(String::with_capacity(60));
    for x in v.iter() {
        s.push(char::from_digit(u32::from(x >> 4), 16).unwrap_or('0'));
        s.push(char::from_digit(u32::from(x & 0x0f), 16).unwrap_or('0'));
    }
    s
}

/// The plates password's rolls needed by dice, hashed: ceil(`bits` / log2 6).
pub fn pw_dice_min(bits: usize) -> usize {
    ((bits as f64) / 6f64.log2()).ceil() as usize
}

/// The plates password's ST-D-01 `<about>`: round(0.6 x `bits`).
pub fn pw_dice_about(bits: usize) -> usize {
    ((bits as f64) * 0.6).round() as usize
}

/// `bits` packed, most significant bit first, in ceil(len / 8) bytes.
fn pack(bits: &[bool]) -> Zeroizing<Vec<u8>> {
    let mut out = Zeroizing::new(vec![0u8; bits.len().div_ceil(8)]);
    for (i, b) in bits.iter().enumerate() {
        if *b {
            out[i / 8] |= 0x80 >> (i % 8);
        }
    }
    out
}

/// The plates password's coin flips (§T19.6): exactly `bits` flips, not all alike.
pub fn pw_coins(input: &str, bits: usize) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    let b = flips(input, bits)?;
    if b.iter().all(|x| *x == b[0]) {
        return Err(Refusal::NotMixed);
    }
    Ok(pack(&b))
}

/// The plates password's dice, hand-checkable: each roll's bits until `bits`.
pub fn pw_dice_hand(rolls: &str, bits: usize) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    let c = chars(rolls);
    if c.is_empty() {
        return Err(Refusal::Empty);
    }
    if let Some(i) = c.iter().position(|c| !('1'..='6').contains(c)) {
        return Err(Refusal::Char("dice", i + 1));
    }
    let mut b: Zeroizing<Vec<bool>> = Zeroizing::new(Vec::new());
    let mut reached = None;
    for (i, c) in c.iter().enumerate() {
        match c {
            '1' => b.extend([false, false]),
            '2' => b.extend([false, true]),
            '3' => b.extend([true, false]),
            '4' => b.extend([true, true]),
            '5' => b.push(false),
            _ => b.push(true),
        }
        if b.len() >= bits {
            reached = Some(i + 1);
            break;
        }
    }
    let Some(k) = reached else {
        return Err(Refusal::PwDiceFew(c.len(), b.len(), bits));
    };
    if c.len() > k {
        return Err(Refusal::PwDiceMany(k, c.len(), bits));
    }
    if c.iter().all(|d| *d == c[0]) {
        return Err(Refusal::NotMixed);
    }
    b.truncate(bits);
    Ok(pack(&b))
}

/// The plates password's dice, hashed: the first `bits` bits of SHA-256 of the
/// rolls as ASCII digits; at least [`pw_dice_min`] rolls.
pub fn pw_dice_hashed(rolls: &str, bits: usize) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    use sha2::{Digest, Sha256};
    let c = chars(rolls);
    if c.is_empty() {
        return Err(Refusal::Empty);
    }
    if let Some(i) = c.iter().position(|c| !('1'..='6').contains(c)) {
        return Err(Refusal::Char("dice", i + 1));
    }
    let m = pw_dice_min(bits);
    if c.len() < m {
        return Err(Refusal::PwDiceMin(m, c.len()));
    }
    if c.iter().all(|d| *d == c[0]) {
        return Err(Refusal::NotMixed);
    }
    let digits: Zeroizing<String> = Zeroizing::new(c.iter().collect());
    let h: Zeroizing<[u8; 32]> = Zeroizing::new(Sha256::digest(digits.as_bytes()).into());
    let b: Zeroizing<Vec<bool>> = Zeroizing::new(
        (0..bits)
            .map(|i| h[i / 8] & (0x80 >> (i % 8)) != 0)
            .collect(),
    );
    Ok(pack(&b))
}

/// The plates password's pills: exactly `n` draws, each a word of the BIP-39
/// English list; the draws are the words (11 bits each).
pub fn pw_pills(input: &str, n: usize) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    use mr_codec::seeds::{SeedLanguage, match_word};
    let draws: Vec<&str> = input.split_whitespace().collect();
    if draws.is_empty() {
        return Err(Refusal::Empty);
    }
    if draws.len() != n {
        return Err(Refusal::PwPillsCount(n, draws.len()));
    }
    let mut ix = Zeroizing::new(Vec::with_capacity(n));
    for (i, w) in draws.iter().enumerate() {
        ix.push(match_word(SeedLanguage::English, w).ok_or(Refusal::PillsWord(i + 1))?);
    }
    if ix.iter().all(|x| *x == ix[0]) {
        return Err(Refusal::NotMixed);
    }
    let b: Zeroizing<Vec<bool>> = Zeroizing::new(
        ix.iter()
            .flat_map(|x| (0..11).rev().map(move |b| (x >> b) & 1 == 1))
            .collect(),
    );
    Ok(pack(&b))
}
