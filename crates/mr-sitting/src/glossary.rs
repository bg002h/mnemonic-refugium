//! The glossary (spec §T13): ST-G-E01 … ST-G-E22, the verb's lookup and the Ctrl-G overlay's order.

/// ST-G-E01 … ST-G-E22 in §T13.2's order; each is `<term>: <text>`.
pub const ENTRIES: [&str; 22] = [
    "card: the wallet card (its mr1 strings): the wallet's public description, which mr-gui makes from the hand-back. It holds no secret: it records which seed fills each seat and how the wallet spends.",
    "seat: a place on the wallet card for one key, numbered @0, @1 and so on. One seed may fill more than one seat.",
    "seed: the secret a signer makes its keys from, written as 12 or 24 words. Each seed of a wallet card has its own letter, A to P, read from its words.",
    "root: a seed kept only to make other seeds again: its plate, titled like ROOT 1: OFFLINE COMPUTER ONLY, regrows the seeds grown from it. A root is never loaded on a signer.",
    "grown: a grown seed is made from a root by BIP-85, so it can be made again from the root's plate (and the root's passphrase, if any) with mr-sitting child.",
    "brought: a brought seed is one its holder already has, typed into the sitting so that its keys go on the wallet card. Its letter is read from its words.",
    "drawn: a drawn seed is a new seed made in the sitting from random bits its holder draws: dice, coin flips or Entropia pills.",
    "hand-checkable: dice, hand-checkable: each roll becomes bits by a fixed table (1 gives 00, 2 gives 01, 3 gives 10, 4 gives 11, 5 gives 0, 6 gives 1), so each word can be checked by hand from its rolls. It needs more rolls than hashed dice.",
    "hashed: dice, hashed: the rolls are mixed by SHA-256 into the seed's bits. Fewer rolls, but no word can be checked by hand.",
    "coins: coin flips: each flip is one bit, H for 1 and T for 0.",
    "pills: Entropia pills: pills drawn one at a time, each landing on a word that gives 11 bits, with a few coin flips for the bits left over.",
    "passphrase: an extra secret typed with a seed's words. The same words with another passphrase make another wallet; empty means none. No plate holds it: its holder keeps it in memory or apart from every plate.",
    "ms1: an ms1 string is the same seed as its words, written another way (codex32, BIP-93): either one alone restores the seed.",
    "plate: a seed's words and its ms1 string, written on paper or engraved on steel under the plate's title. It restores that seed, so it is a secret.",
    "plates-file: the plates file is the sealed payload mr-sitting writes to the SeedHammer for the steel plates, encrypted with the plates password. On this computer it is kept only in RAM and wiped when the sitting ends; the copy written to the SeedHammer stays in it until it is erased (the Steel plates step erases it, or mr-sitting erase-sealed).",
    "phone-wallet: the phone wallet seed is made from its holder's seed by BIP-85, for a phone wallet app or mr-gui's hot wallet, with a letter no other seed of the wallet card has.",
    "bip85: BIP-85 is a published way to make child seeds from a seed: the same seed always gives the same child at the same number.",
    "hand-back: the hand-back is the file the sitting writes for mr-gui: each seed's public keys and fingerprints, and no secret. mr-gui makes the wallet card from it.",
    "wallet-check: the wallet check (closing check): once mr-gui has made the wallet card, the sitting reads it back and works each seat's key out again from the seeds it holds, proving that each seat this sitting's seeds fill on the wallet card holds that seed's key. It comes before any deposit.",
    "fingerprint: a short public number (8 hex digits) that names a seed with its passphrase: another passphrase gives another fingerprint.",
    "practice: practice mode (mr-sitting practice) runs a stored sitting on signet with every answer filled in from published values. Nothing made there is a real wallet.",
    "bootsel: BOOTSEL is the SeedHammer's mode for being written by a computer: hold its BOOTSEL button while you plug its USB cable into the computer, then let go. mr-sitting writes and erases the sealed payload only in this mode.",
];

/// ST-G-01.
pub const ST_G_01: &str =
    "mr-sitting glossary: each term and what it means (mr-sitting glossary <term> shows one):";

/// ST-G-02, `<term>` filled.
pub fn st_g_02(term: &str) -> String {
    format!("mr-sitting: there is no glossary entry {term}: mr-sitting glossary lists them")
}

/// ST-G-03.
pub const ST_G_03: &str = "What the words on this screen mean, then the rest (Esc closes):";

/// The entry's term: the text before its first `: `.
fn term_of(entry: &str) -> &str {
    entry.split_once(": ").map_or(entry, |(t, _)| t)
}

/// §T13.1: the entry named by `words` joined by a space, matched after ASCII case folding with spaces read as `-`.
pub fn lookup(words: &[String]) -> Option<&'static str> {
    let want = words.join(" ").to_ascii_lowercase().replace(' ', "-");
    ENTRIES.iter().copied().find(|e| term_of(e) == want)
}

/// The spellings of an entry's term the overlay looks for in a screen (§T13.3).
fn spellings(term: &str) -> Vec<String> {
    let mut v = vec![term.to_owned()];
    match term {
        "phone-wallet" => v.push("phone wallet".into()),
        "plates-file" => v.push("plates file".into()),
        "wallet-check" => v.push("wallet check".into()),
        "bip85" => v.push("bip-85".into()),
        "coins" => v.push("coin".into()),
        _ => {}
    }
    v
}

/// Whether `needle` occurs in `hay` (both folded) at a word start: at its first
/// character or after a character that is not a letter, a digit or `-`.
fn at_word_start(hay: &str, needle: &str) -> bool {
    hay.match_indices(needle).any(|(i, _)| {
        i == 0
            || hay[..i]
                .chars()
                .next_back()
                .is_some_and(|c| !(c.is_ascii_alphanumeric() || c == '-'))
    })
}

/// §T13.3's overlay lines for a screen whose body is `body`: ST-G-03, the entries
/// whose term the body holds, an empty line when both groups hold an entry, the rest.
pub fn overlay_lines(body: &str) -> Vec<String> {
    let folded = body.to_ascii_lowercase();
    let (here, rest): (Vec<&str>, Vec<&str>) = ENTRIES.iter().copied().partition(|e| {
        spellings(term_of(e))
            .iter()
            .any(|s| at_word_start(&folded, s))
    });
    let mut out = vec![ST_G_03.to_owned()];
    out.extend(here.iter().map(|e| (*e).to_owned()));
    if !here.is_empty() && !rest.is_empty() {
        out.push(String::new());
    }
    out.extend(rest.iter().map(|e| (*e).to_owned()));
    out
}
