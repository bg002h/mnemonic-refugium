//! Fold I, phase FI-2 (plan `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3
//! FI-2, item (4)): root mode's walk 2b (W-14 stage 1, in place of fold I's
//! chain), letter mask, sources, published
//! tails and the root's two forms (spec §5c *Root mode*, L13457–13692 at
//! `11b3cdde`; the `TREZOR` vector at L14085). Every vector is the spec's,
//! as it prints it.
//!
//! No input written here is a fresh root: the roots are the spec's own
//! (published, so refused by `mr`), and every other root or draw string is
//! built at run time from a hash of a label, so the repo's letter-A scan
//! (`fi2_scan.rs` in the CLI tests) finds no unlisted phrase in this file.

use std::fmt::Write as _;

use bitcoin::bip32::Xpriv;
use mr_codec::Error;
use mr_codec::bip85::{self, ChainLink, GROWN_BASE, GROWN_WINDOW, PUBLISHED_TEST_TAILS};
use mr_codec::root::{self, Source};
use mr_codec::seeds::{letter_of, mask_of};
use sha2::{Digest, Sha256};

/// BIP-85's test master key (bitcoin/bips `bip-0085.mediawiki`, "Test
/// vectors"; also `m10a_common::BIP85_XPRV`).
const BIP85_XPRV: &str = "xprv9s21ZrQH143K2LBWUUQRFXhucrQqBpKdRRxNVq2zBqsx8HVqFk2uYo8kmbaLLHRdqtQpUm98uKfu3vca1LqdGhUtyoFnCNkfmXRyPXLjbKb";

/// Mask {B … P}.
const FULL: u16 = 0x7fff;
/// Mask {B, D}.
const BD: u16 = 0x5000;
/// Mask {B … H}.
const BH: u16 = 0x7f00;

fn letter(c: char) -> u8 {
    c as u8 - b'A'
}

fn mask(letters: &str) -> u16 {
    letters
        .chars()
        .map(|c| 1u16 << (15 - letter(c)))
        .fold(0, |a, b| a | b)
}

fn hex(b: &[u8]) -> String {
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn words_of(entropy: &[u8]) -> String {
    bip39::Mnemonic::from_entropy(entropy).unwrap().to_string()
}

fn entropy_of(words: &str) -> Vec<u8> {
    bip39::Mnemonic::parse_in(bip39::Language::English, words)
        .unwrap()
        .to_entropy()
}

/// A master key from words and a passphrase, built here (not through
/// `mr_codec::root`), so the walk 2b rows test `grown()` alone.
fn master(words: &str, passphrase: &str) -> Xpriv {
    let m = bip39::Mnemonic::parse_in(bip39::Language::English, words).unwrap();
    Xpriv::new_master(bitcoin::NetworkKind::Main, &m.to_seed(passphrase)).unwrap()
}

fn fp(x: &Xpriv) -> String {
    x.fingerprint(&bitcoin::secp256k1::Secp256k1::new())
        .to_string()
}

/// Walk 2b over every letter of `mask`, B first: one `grown()` per letter
/// (spec §5c *Walk 2b*: "walk 2b (above) runs once for each letter whose
/// mask bit is set").
fn grown_mask(x: &Xpriv, coin: u32, mask: u16) -> Vec<ChainLink> {
    (1u8..=15)
        .filter(|l| (mask >> (15 - l)) & 1 == 1)
        .map(|l| bip85::grown(x, coin, l).unwrap())
        .collect()
}

/// `(letter, index)` of each link.
fn indexes(links: &[ChainLink]) -> Vec<(char, u32)> {
    links
        .iter()
        .map(|l| ((b'A' + l.letter) as char, l.index))
        .collect()
}

/// `(letter, index, fingerprint)` of each link.
fn triples(links: &[ChainLink]) -> Vec<(char, u32, String)> {
    links
        .iter()
        .map(|l| {
            (
                (b'A' + l.letter) as char,
                l.index,
                l.fingerprint.to_string(),
            )
        })
        .collect()
}

fn link(links: &[ChainLink], c: char) -> (u32, String) {
    let l = links.iter().find(|l| l.letter == letter(c)).unwrap();
    (l.index, l.fingerprint.to_string())
}

/// `n` bytes from a label, never a literal.
fn bytes(label: &str, n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0u32;
    while out.len() < n {
        let mut h = Sha256::new();
        h.update(label.as_bytes());
        h.update(i.to_be_bytes());
        out.extend_from_slice(&h.finalize());
        i += 1;
    }
    out.truncate(n);
    out
}

/// 237 flips from a label (`H` = 1, `T` = 0), built at run time.
fn flips(label: &str) -> String {
    let b = bytes(label, 30);
    (0..237)
        .map(|i| {
            if (b[i / 8] >> (7 - i % 8)) & 1 == 1 {
                'H'
            } else {
                'T'
            }
        })
        .collect()
}

/// The spec's coins vector: 237 flips, flip i = i mod 2 (T H T H …).
fn spec_coins() -> String {
    (0..237)
        .map(|i| if i % 2 == 1 { 'H' } else { 'T' })
        .collect()
}

/// The spec's dice vector: 99 rolls, `123456 ×16` then `123`.
fn spec_dice() -> String {
    format!("{}123", "123456".repeat(16))
}

/// The spec's pills vector: the list's first 22 words.
const SPEC_PILLS: &str = "abandon ability able about above absent absorb abstract absurd abuse access accident account accuse achieve acid acoustic acquire across act action actor";

fn bit(e: &[u8], i: usize) -> bool {
    (e[i / 8] >> (7 - i % 8)) & 1 == 1
}

/// A root's 237-bit tail (bits 19–255) as 60 hex digits.
fn tail_hex(e: &[u8]) -> String {
    let mut v = [0u8; 30];
    for i in 0..237 {
        if bit(e, 19 + i) {
            let j = 3 + i;
            v[j / 8] |= 1 << (7 - j % 8);
        }
    }
    hex(&v)
}

/// A root's entropy from a mask and a tail given as 60 hex digits.
fn root_entropy(mask: u16, tail: &str) -> [u8; 32] {
    let t = unhex(tail);
    let mut e = [0u8; 32];
    for i in 0..15 {
        if (mask >> (14 - i)) & 1 == 1 {
            e[(4 + i) / 8] |= 1 << (7 - (4 + i) % 8);
        }
    }
    for i in 0..237 {
        let j = 3 + i;
        if (t[j / 8] >> (7 - j % 8)) & 1 == 1 {
            let k = 19 + i;
            e[k / 8] |= 1 << (7 - k % 8);
        }
    }
    e
}

// ---- walk 2b ---------------------------------------------------------------

#[test]
fn fi_chain_bip85_test_xprv_full_mask_mainnet_signet() {
    // Spec §5c *Walk 2b*: walk 2b unit vector (1), the BIP-85 test xprv,
    // every letter (W-14 stage 1; formerly `chain()`'s full-mask loop).
    let x: Xpriv = BIP85_XPRV.parse().unwrap();
    let main = grown_mask(&x, 0, FULL);
    let want_main = [
        270052, 270036, 270034, 270032, 270058, 270030, 270033, 270031, 270038, 270076, 270042,
        270028, 270075, 270029, 270041,
    ];
    let signet = grown_mask(&x, 1, FULL);
    let want_signet = [
        274141, 274132, 274127, 274145, 274131, 274149, 274158, 274155, 274126, 274130, 274129,
        274143, 274150, 274128, 274166,
    ];
    let letters: Vec<char> = ('B'..='P').collect();
    let pair = |w: &[u32]| -> Vec<(char, u32)> {
        letters.iter().copied().zip(w.iter().copied()).collect()
    };
    assert_eq!(indexes(&main), pair(&want_main));
    assert_eq!(indexes(&signet), pair(&want_signet));
    assert_eq!(GROWN_BASE, 270_028);
    assert_eq!(GROWN_WINDOW, 4096);
    // Each link's words are the BIP-85 24-word child at its index, and its
    // fingerprint that child's (no passphrase).
    for l in main.iter().chain(signet.iter()) {
        let e = bip85::bip39_entropy(&x, 24, l.index).unwrap();
        assert_eq!(*l.words, words_of(&e));
        assert_eq!(letter_of(&e), l.letter);
        assert_eq!(l.fingerprint.to_string(), fp(&master(&l.words, "")));
    }
}

#[test]
fn fi_chain_abandon_art_full_mask_base_inclusive() {
    // Spec §5c *Walk 2b*: walk 2b unit vector (2), `abandon ×23 art`; mask
    // 0, so walk 2b only (T4m refuses it as a root).
    let words = format!("{} art", ["abandon"; 23].join(" "));
    let x = master(&words, "");
    assert_eq!(fp(&x), "5436d724");
    assert_eq!(mask_of(&entropy_of(&words)), 0);
    let main = grown_mask(&x, 0, FULL);
    assert_eq!(main.len(), 15);
    assert_eq!(
        link(&main, 'B'),
        (270028, "df53676e".into()),
        "the base itself"
    );
    assert_eq!(link(&main, 'C'), (270040, "ec4b328e".into()));
    assert_eq!(link(&main, 'D'), (270035, "8ad1ba40".into()));
    assert_eq!(link(&main, 'P'), (270081, "b4c665be".into()));
    let signet = grown_mask(&x, 1, FULL);
    assert_eq!(link(&signet, 'B'), (274135, "9a34e2e5".into()));
    assert_eq!(link(&signet, 'P'), (274125, "c4cf0002".into()));
}

#[test]
fn fi_chain_two_miss_rules_count_toward_window() {
    // Spec §5c *Walk 2b*: a miss (k invalid, or the child's own BIP-39 seed
    // gives an invalid master key) "spends its index" (never retried).
    // Neither occurs in practice (< 2^-127), so the miss is injected through
    // the test probe.
    let x: Xpriv = BIP85_XPRV.parse().unwrap();
    let b = letter('B');
    let plain = bip85::grown(&x, 0, b).unwrap();
    assert_eq!(indexes(&[plain]), vec![('B', 270052)]);
    for kind in [
        bip85::GrownMiss::KeyInvalid,
        bip85::GrownMiss::MasterInvalid,
    ] {
        let miss = |i: u32| (i == 270052).then_some(kind);
        let moved = bip85::grown_probe(&x, 0, b, GROWN_WINDOW, &miss).unwrap();
        let next = moved.index;
        assert!(next > 270052, "{kind:?}: B moves past the missed index");
        // The missed index is spent: the window that just reaches the next
        // B finds it, one index less refuses T3g.
        let w = next - GROWN_BASE + 1;
        assert_eq!(bip85::grown_probe(&x, 0, b, w, &miss).unwrap().index, next);
        assert!(matches!(
            bip85::grown_probe(&x, 0, b, w - 1, &miss),
            Err(Error::GrownWindowExhausted { letter: 'B', .. })
        ));
        // The same window without a miss: B at 270052.
        let none = |_: u32| None;
        assert_eq!(
            bip85::grown_probe(&x, 0, b, w - 1, &none).unwrap().index,
            270052
        );
    }
    // A child master miss is only looked for at a letter match: a miss at
    // an index of another letter changes nothing.
    let other = |i: u32| (i == 270053).then_some(bip85::GrownMiss::MasterInvalid);
    assert_eq!(
        bip85::grown_probe(&x, 0, b, GROWN_WINDOW, &other)
            .unwrap()
            .index,
        270052
    );
}

#[test]
fn fi_chain_t3_window_exhausted() {
    // Spec §5c *Walk 2b*: T3g, "root <n>'s grown window passes index
    // <b+4095> without letter <L>". The BIP-85 test key's P is at 270041 =
    // base + 13: a window of 14 indexes holds it, 13 does not.
    let x: Xpriv = BIP85_XPRV.parse().unwrap();
    let none = |_: u32| None;
    let p = letter('P');
    assert_eq!(
        bip85::grown_probe(&x, 0, p, 14, &none).unwrap().index,
        270041
    );
    let e = bip85::grown_probe(&x, 0, p, 13, &none).unwrap_err();
    assert!(matches!(
        e,
        Error::GrownWindowExhausted {
            root: 1,
            last: 270040,
            letter: 'P'
        }
    ));
    assert_eq!(
        e.to_string(),
        "root 1's grown window passes index 270040 without letter P"
    );
    // Signet's window starts at 274124.
    let e = bip85::grown_probe(&x, 1, letter('B'), 1, &none).unwrap_err();
    assert_eq!(
        e.to_string(),
        "root 1's grown window passes index 274124 without letter B"
    );
    // `create`'s root <n>.
    assert_eq!(
        e.for_root(3).to_string(),
        "root 3's grown window passes index 274124 without letter B"
    );
}

// ---- the letter mask -------------------------------------------------------

#[test]
fn fi_mask_bits_word1_word2_layout() {
    // Spec §5c L13523–13531: entropy := letter A (bits 0–3) ‖ mask (bits
    // 4–18, B first) ‖ 237 random bits; mask bit for L is entropy bit 3 + L;
    // word 1's index = mask >> 8, word 2's = ((mask & 0xFF) << 3) + r.
    let draws = flips("fi2 layout");
    let tail: Vec<bool> = draws.chars().map(|c| c == 'H').collect();
    let r = (u16::from(tail[0]) << 2) | (u16::from(tail[1]) << 1) | u16::from(tail[2]);
    let en = mr_codec::seeds::SeedLanguage::English.words();
    let mut masks: Vec<u16> = (1..=15).map(|l| 1u16 << (15 - l)).collect();
    masks.extend([BD, BH, FULL, mask("CEGIKMO")]);
    for m in masks {
        let e = root::draws_entropy(Source::Coins, &draws, m).unwrap();
        assert_eq!(letter_of(&e[..]), 0, "letter A");
        assert_eq!(mask_of(&e[..]), m);
        for l in 1..=15usize {
            assert_eq!(
                bit(&e[..], 3 + l),
                (m >> (15 - l)) & 1 == 1,
                "mask {m:#06x} letter {l}"
            );
        }
        for (i, t) in tail.iter().enumerate() {
            assert_eq!(bit(&e[..], 19 + i), *t, "random bit {i}");
        }
        let w = words_of(&e[..]);
        let w: Vec<&str> = w.split(' ').collect();
        assert_eq!(w[0], en[usize::from(m >> 8)], "word 1 of mask {m:#06x}");
        assert_eq!(
            w[1],
            en[usize::from(((m & 0xff) << 3) + r)],
            "word 2 of mask {m:#06x}"
        );
        assert!(usize::from(m >> 8) < 128, "word 1 is in block A");
    }
}

#[test]
fn fi_mask_reading_bd_vector() {
    // Spec §5c *The letter mask*: mask {B, D} = 0x5000, zero tail; its
    // children walk 2b's (W-14 stage 1).
    let mut e = vec![0u8; 32];
    e[0] = 0x0a;
    assert_eq!(
        words_of(&e),
        format!("anxiety {} actual", ["abandon"; 22].join(" "))
    );
    assert_eq!(mask_of(&e), BD);
    let x = master(&words_of(&e), "");
    assert_eq!(fp(&x), "e99e4776");
    let main = grown_mask(&x, 0, mask_of(&e));
    assert_eq!(
        triples(&main),
        vec![
            ('B', 270081, "c8ebb7a4".into()),
            ('D', 270045, "aad17b2f".into())
        ]
    );
    let signet = grown_mask(&x, 1, mask_of(&e));
    assert_eq!(
        triples(&signet),
        vec![
            ('B', 274150, "f7df795e".into()),
            ('D', 274126, "a019e1fc".into())
        ]
    );
}

#[test]
fn fi_mask_reading_b_to_h_vector() {
    // Spec §5c *The letter mask*: mask {B … H} = 0x7f00, zero tail; its
    // children walk 2b's (W-14 stage 1).
    let words = format!("avocado {} awful", ["abandon"; 22].join(" "));
    let e = entropy_of(&words);
    assert_eq!(hex(&e), format!("0fe0{}", "0".repeat(60)));
    assert_eq!(mask_of(&e), BH);
    let x = master(&words, "");
    assert_eq!(fp(&x), "35086045");
    let main = grown_mask(&x, 0, mask_of(&e));
    assert_eq!(
        triples(&main),
        vec![
            ('B', 270059, "edf4d585".into()),
            ('C', 270063, "3bb9a13d".into()),
            ('D', 270034, "0c439bc3".into()),
            ('E', 270043, "a03b7fac".into()),
            ('F', 270038, "5808d2f6".into()),
            ('G', 270031, "89058b16".into()),
            ('H', 270042, "30683f6d".into()),
        ]
    );
    let signet = grown_mask(&x, 1, mask_of(&e));
    assert_eq!(
        triples(&signet),
        vec![
            ('B', 274125, "f3a6e61a".into()),
            ('C', 274145, "d7db3e82".into()),
            ('D', 274128, "73a13099".into()),
            ('E', 274140, "fd0e2aee".into()),
            ('F', 274124, "def5f257".into()),
            ('G', 274148, "23f8adb9".into()),
            ('H', 274170, "3954c284".into()),
        ]
    );
}

#[test]
fn fi_mask_reading_b_to_p_vector() {
    // Spec §5c *The letter mask*: mask {B … P} = 0x7fff, zero tail; its
    // children walk 2b's (W-14 stage 1).
    let words = format!("avocado yellow {} apart", ["abandon"; 21].join(" "));
    let e = entropy_of(&words);
    assert_eq!(mask_of(&e), FULL);
    let x = master(&words, "");
    assert_eq!(fp(&x), "919d98ca");
    let main = grown_mask(&x, 0, mask_of(&e));
    assert_eq!(main.len(), 15);
    assert_eq!(link(&main, 'B'), (270058, "3d5b4c4b".into()));
    assert_eq!(link(&main, 'P'), (270052, "4073cda3".into()));
    let signet = grown_mask(&x, 1, mask_of(&e));
    assert_eq!(link(&signet, 'B'), (274131, "9deb8263".into()));
    assert_eq!(link(&signet, 'P'), (274132, "41468f61".into()));
}

// ---- the root: T4, T4m ----------------------------------------------------

#[test]
fn fi_root_t4_letter_not_a_refused() {
    // W-14 stage 3 (SPEC_w14_stage3_root.md 3.2, 4.2, 4.3): T4 is now the
    // warning G10a. A root whose letter is not A is read, on the words and
    // on the ms1 string; its plate names no letter and G10a is returned for
    // the caller to print. A letter-A plate names its mask and has none.
    let g10a = |n: usize, l: char| {
        format!(
            "warning: root {n} has letter {l}: a root has letter A by convention, and only a letter-A plate's words 1\u{2013}2 name letters; this plate names none"
        )
    };
    let mut e = bytes("fi2 t4", 32);
    e[0] = (e[0] & 0x0f) | 0x10; // letter B
    let r = root::read_root(2, &words_of(&e)).expect("a letter-B root is read");
    assert_eq!(&r[..], &e[..]);
    assert_ne!(mask_of(&e), 0, "the fixture's words 1-2 carry mask bits");
    assert_eq!(root::plate_letters(2, &r), (0, Some(g10a(2, 'B'))));
    let ms1 = ms_codec::encode(ms_codec::Tag::ENTR, &ms_codec::Payload::Entr(e.clone())).unwrap();
    let r = root::read_root(1, &ms1).expect("a letter-B ms1 root is read");
    assert_eq!(root::plate_letters(1, &r), (0, Some(g10a(1, 'B'))));
    e[0] = (e[0] & 0x0f) | 0xf0; // letter P
    let r = root::read_root(1, &words_of(&e)).expect("a letter-P root is read");
    assert_eq!(root::plate_letters(1, &r), (0, Some(g10a(1, 'P'))));
    e[0] &= 0x0f; // letter A
    let r = root::read_root(1, &words_of(&e)).expect("a letter-A root is read");
    assert_eq!(root::plate_letters(1, &r), (mask_of(&e), None));
    // The published-tail refusal still runs on a plate of another letter.
    let mut p = root_entropy(mask("BD"), PUBLISHED_TEST_TAILS[0].tail);
    p[0] |= 0x10; // letter B
    assert!(matches!(
        root::read_root(3, &words_of(&p)),
        Err(Error::RootPublished(3))
    ));
}

// ---- the sources -----------------------------------------------------------

#[test]
fn fi_root_source_coins_vector() {
    // Spec §5c *Entropy for a root*, `--from coins`; its children walk 2b's
    // (W-14 stage 1).
    let e = root::draws_entropy(Source::Coins, &spec_coins(), BD).unwrap();
    assert_eq!(hex(&e[..]), format!("0a000{}", "a".repeat(59)));
    let mut want = vec!["anxiety", "able"];
    for _ in 0..10 {
        want.extend(["primary", "fetch"]);
    }
    want.extend(["primary", "evoke"]);
    assert_eq!(words_of(&e[..]), want.join(" "));
    // H = 1, T = 0, or 1/0 as typed; whitespace ignored.
    let ones: String = spec_coins()
        .chars()
        .map(|c| if c == 'H' { '1' } else { '0' })
        .collect();
    assert_eq!(*root::draws_entropy(Source::Coins, &ones, BD).unwrap(), *e);
    let spaced: String = spec_coins()
        .chars()
        .enumerate()
        .flat_map(|(i, c)| [c, if i % 10 == 9 { '\n' } else { ' ' }])
        .collect();
    assert_eq!(
        *root::draws_entropy(Source::Coins, &spaced, BD).unwrap(),
        *e
    );
    let x = root::root_master(&e, "").unwrap();
    assert_eq!(fp(&x), "67db4865");
    assert_eq!(
        triples(&grown_mask(&x, 0, BD)),
        vec![
            ('B', 270060, "40e06d27".into()),
            ('D', 270032, "42c7e1c0".into())
        ]
    );
    assert_eq!(
        triples(&grown_mask(&x, 1, BD)),
        vec![
            ('B', 274186, "0cb706c7".into()),
            ('D', 274155, "5c29f446".into())
        ]
    );
}

#[test]
fn fi_root_source_dice_vector() {
    // Spec §5c *Entropy for a root*, `--from dice`; its children walk 2b's,
    // equal to fold I's ("no D lies before B's index").
    let rolls = spec_dice();
    assert_eq!(rolls.len(), 99);
    assert_eq!(
        hex(&Sha256::digest(rolls.as_bytes())),
        "5588d3630bd19f6375b7bd922457af34ea9c74f00807566a1cf808e445dc8c20"
    );
    let e = root::draws_entropy(Source::Dice, &rolls, BD).unwrap();
    assert_eq!(
        hex(&e[..]),
        "0a000ab11a6c617a33ec6eb6f7b2448af5e69d538e9e0100eacd439f011c88bb"
    );
    assert_eq!(
        words_of(&e[..]),
        "anxiety able proof crumble ship rug soul miss report rural muffin bicycle fury exchange evolve stable absurd also rebuild mango useless mixture carry joy"
    );
    // The canonical roll string has no separators.
    let spaced: String = rolls.chars().flat_map(|c| [c, ' ']).collect();
    assert_eq!(*root::draws_entropy(Source::Dice, &spaced, BD).unwrap(), *e);
    let x = root::root_master(&e, "").unwrap();
    assert_eq!(fp(&x), "432124d8");
    assert_eq!(
        triples(&grown_mask(&x, 0, BD)),
        vec![
            ('B', 270035, "61a31759".into()),
            ('D', 270052, "16d7c917".into())
        ]
    );
    assert_eq!(
        triples(&grown_mask(&x, 1, BD)),
        vec![
            ('B', 274127, "d5576a9e".into()),
            ('D', 274162, "07583433".into())
        ]
    );
}

#[test]
fn fi_root_source_pills_vector_and_letters_b_to_h() {
    // Spec §5c *Entropy for a root*, `--from pills`; its children walk 2b's
    // (W-14 stage 1).
    let e = root::draws_entropy(Source::Pills, SPEC_PILLS, BD).unwrap();
    assert_eq!(
        hex(&e[..]),
        "0a000000008020060100280600e0200480a0160300680e01e040088120260500"
    );
    assert_eq!(
        words_of(&e[..]),
        "anxiety abandon abandon absurd acoustic adapt advice agree alcohol alpha amount animal anxiety arch army artist asthma audit avoid baby bamboo basic beef bind"
    );
    let x = root::root_master(&e, "").unwrap();
    assert_eq!(fp(&x), "7a39df0e");
    assert_eq!(
        triples(&grown_mask(&x, 0, BD)),
        vec![
            ('B', 270037, "5c91eaeb".into()),
            ('D', 270028, "a916280f".into())
        ]
    );
    assert_eq!(
        triples(&grown_mask(&x, 1, BD)),
        vec![
            ('B', 274132, "bb0aa54e".into()),
            ('D', 274129, "46a4e342".into())
        ]
    );
    // The same 22 draws with `--letters B,C,D,E,F,G,H`.
    let e = root::draws_entropy(Source::Pills, SPEC_PILLS, mask("BCDEFGH")).unwrap();
    let w = words_of(&e[..]);
    let w: Vec<&str> = w.split(' ').collect();
    assert_eq!(&w[..4], &["avocado", "abandon", "abandon", "absurd"]);
    assert_eq!(&w[22..], &["beef", "arm"]);
    let x = root::root_master(&e, "").unwrap();
    assert_eq!(fp(&x), "128017c0");
    let main = grown_mask(&x, 0, mask_of(&e[..]));
    assert_eq!(main.len(), 7);
    assert_eq!(link(&main, 'B'), (270043, "8c6cf00c".into()));
    assert_eq!(link(&main, 'H'), (270031, "7efcf7b0".into()));
    let signet = grown_mask(&x, 1, mask_of(&e[..]));
    assert_eq!(link(&signet, 'B'), (274152, "d572f94b".into()));
    assert_eq!(link(&signet, 'H'), (274133, "17a6f610".into()));
}

#[test]
fn fi_root_source_all_equal_refused() {
    // Spec §5c L13582: "a tail whose 237 bits are all equal, dice rolls all
    // one digit (checked on the raw rolls, before hashing), or 22 equal
    // draws are refused on every network".
    const MIXED: &str = "every source gives mixed bits: this input is a test pattern or a mistake";
    let refused = |s: Source, input: String| {
        let e = root::root_from_draws(s, &input, BD).unwrap_err();
        assert!(matches!(e, Error::RootDrawsNotMixed), "{s:?}: {e}");
        assert_eq!(e.to_string(), MIXED);
    };
    refused(Source::Coins, "H".repeat(237));
    refused(Source::Coins, "T".repeat(237));
    refused(Source::Coins, "1".repeat(237));
    for d in '1'..='6' {
        refused(Source::Dice, d.to_string().repeat(99));
        refused(Source::Dice, d.to_string().repeat(92));
    }
    for w in ["zoo", "abandon", "letter"] {
        refused(Source::Pills, vec![w; 22].join(" "));
    }
    // 21 equal draws and one other: mixed.
    let mut draws = vec!["zoo"; 21];
    draws.push("letter");
    assert!(root::root_from_draws(Source::Pills, &draws.join(" "), BD).is_ok());
}

#[test]
fn fi_root_source_empty_input_refused() {
    // Spec §5c L13580: "Nothing is padded, ever; empty input is refused".
    for input in ["", " ", "\n\n", " \t \n "] {
        let c = root::root_from_draws(Source::Coins, input, BD).unwrap_err();
        assert!(matches!(c, Error::RootCoinsCount(0)));
        assert_eq!(
            c.to_string(),
            "coins: give exactly 237 flips (H/T), you gave 0"
        );
        let d = root::root_from_draws(Source::Dice, input, BD).unwrap_err();
        assert!(matches!(d, Error::RootDiceCount(0)));
        assert_eq!(d.to_string(), "dice: at least 92 rolls, you gave 0");
        let p = root::root_from_draws(Source::Pills, input, BD).unwrap_err();
        assert!(matches!(p, Error::RootPillsCount(0)));
        assert_eq!(p.to_string(), "pills: give exactly 22 draws, you gave 0");
    }
}

// ---- published tails -------------------------------------------------------

#[test]
fn fi_root_published_tail_refused_any_mask() {
    // Spec §5c L13617: "The tail alone fixes a root up to its 2¹⁵ masks, so
    // a match is refused whatever the mask: `mr root` compares the raw input
    // and the tail; `create --root` and `mr child`, which see only the root,
    // compare its tail".
    const TEXT: &str = "root 1 is made from a published test vector's draws: its words are guessable from the spec; make a new root from new draws";
    // `mr root`: the dice vector's rolls with `--letters B,C`, and each
    // source's vector under other masks.
    for m in [mask("BC"), BD, mask("B"), FULL, mask("EF")] {
        for (s, input) in [
            (Source::Dice, spec_dice()),
            (Source::Coins, spec_coins()),
            (Source::Pills, SPEC_PILLS.to_owned()),
        ] {
            let e = root::root_from_draws(s, &input, m).unwrap_err();
            assert!(matches!(e, Error::RootPublished(1)), "{s:?} {m:#06x}: {e}");
            assert_eq!(e.to_string(), TEXT);
        }
    }
    // `create --root` and `mr child`: every listed tail, as words and as
    // its ms1 string, under masks other than its own.
    assert!(!PUBLISHED_TEST_TAILS.is_empty());
    for p in PUBLISHED_TEST_TAILS {
        for m in [mask("B"), mask("BC"), mask("D"), FULL, mask("CEGIKMO")] {
            let e = root_entropy(m, p.tail);
            assert!(
                matches!(
                    root::read_root(2, &words_of(&e)),
                    Err(Error::RootPublished(2))
                ),
                "{} {m:#06x}",
                p.name
            );
            let ms1 = root::root_plate_string(&e).unwrap();
            assert!(matches!(
                root::read_root(1, &ms1),
                Err(Error::RootPublished(1))
            ));
        }
    }
    // A tail one bit away from a published one is accepted.
    let mut e = root_entropy(BD, PUBLISHED_TEST_TAILS[0].tail);
    e[31] ^= 1;
    assert!(root::read_root(1, &words_of(&e)).is_ok());
}

#[test]
fn fi_root_published_list_holds_every_spec_root() {
    // Spec §5c L13590–13598: the list holds the tail (bits 19–255) and the
    // raw source input of every root printed in the spec: the three
    // zero-tail roots, the three source vectors, the {B … H} pills root,
    // and walk 2b's `abandon ×23 art`; plus the five pre-fold letter-A
    // tails of the m10a corpus vectors (plan D10), each naming its file.
    let listed = |tail: &str| PUBLISHED_TEST_TAILS.iter().any(|p| p.tail == tail);
    let art = format!("{} art", ["abandon"; 23].join(" "));
    let zero_bd = format!("anxiety {} actual", ["abandon"; 22].join(" "));
    let zero_bh = format!("avocado {} awful", ["abandon"; 22].join(" "));
    let zero_bp = format!("avocado yellow {} apart", ["abandon"; 21].join(" "));
    let dice_words = "anxiety able proof crumble ship rug soul miss report rural muffin bicycle fury exchange evolve stable absurd also rebuild mango useless mixture carry joy";
    let pills_words = "anxiety abandon abandon absurd acoustic adapt advice agree alcohol alpha amount animal anxiety arch army artist asthma audit avoid baby bamboo basic beef bind";
    let mut roots: Vec<Vec<u8>> = [&art, &zero_bd, &zero_bh, &zero_bp]
        .iter()
        .map(|w| entropy_of(w))
        .collect();
    roots.push(entropy_of(dice_words));
    roots.push(entropy_of(pills_words));
    roots.push(
        root::draws_entropy(Source::Coins, &spec_coins(), BD)
            .unwrap()
            .to_vec(),
    );
    roots.push(
        root::draws_entropy(Source::Pills, SPEC_PILLS, mask("BCDEFGH"))
            .unwrap()
            .to_vec(),
    );
    assert_eq!(roots.len(), 8);
    for e in &roots {
        assert!(listed(&tail_hex(e)), "{} is not listed", tail_hex(e));
    }
    // The raw inputs.
    let inputs: Vec<(Source, &str)> = PUBLISHED_TEST_TAILS
        .iter()
        .filter_map(|p| p.input)
        .collect();
    assert!(inputs.contains(&(Source::Coins, spec_coins().as_str())));
    assert!(inputs.contains(&(Source::Dice, spec_dice().as_str())));
    assert!(inputs.contains(&(Source::Pills, SPEC_PILLS)));
    // Eight spec roots, five m10a tails.
    assert_eq!(PUBLISHED_TEST_TAILS.len(), 13);
    let m10a: Vec<_> = PUBLISHED_TEST_TAILS
        .iter()
        .filter(|p| p.name.contains("m10a_"))
        .collect();
    assert_eq!(m10a.len(), 5);
    for p in m10a {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
        // Each names its vector file(s); the tail is a 24-word letter-A
        // phrase in each file it names.
        let files: Vec<&str> = p
            .name
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|w| w.starts_with("m10a_") && w.ends_with(".json"))
            .collect();
        assert!(!files.is_empty(), "{}", p.name);
        for f in files {
            let text = std::fs::read_to_string(dir.join(f)).unwrap();
            assert!(
                letter_a_tails(&text).contains(&p.tail.to_owned()),
                "{} not in {f}",
                p.tail
            );
        }
    }
}

/// The tails of every 24-word English letter-A phrase in `text` (plan
/// Appendix A7's window).
fn letter_a_tails(text: &str) -> Vec<String> {
    let en = mr_codec::seeds::SeedLanguage::English.words();
    let toks: Vec<&str> = text
        .split(|c: char| !c.is_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    let mut out = Vec::new();
    for w in toks.windows(24) {
        let Some(ix): Option<Vec<usize>> =
            w.iter().map(|t| en.iter().position(|x| x == t)).collect()
        else {
            continue;
        };
        if ix[0] >= 128 {
            continue;
        }
        if let Ok(m) = bip39::Mnemonic::parse_in(bip39::Language::English, w.join(" ")) {
            out.push(tail_hex(&m.to_entropy()));
        }
    }
    out
}

// ---- the passphrase vector -------------------------------------------------

#[test]
fn fi_root_passphrase_trezor_vector() {
    // Spec §5c *Passphrases*: the dice root with passphrase `TREZOR`; its
    // children walk 2b's (W-14 stage 1).
    let e = root::draws_entropy(Source::Dice, &spec_dice(), BD).unwrap();
    assert_eq!(fp(&root::root_master(&e, "").unwrap()), "432124d8");
    let x = root::root_master(&e, "TREZOR").unwrap();
    assert_eq!(fp(&x), "a80f1dc9");
    assert_eq!(
        triples(&grown_mask(&x, 0, BD)),
        vec![
            ('B', 270036, "73577dbe".into()),
            ('D', 270028, "7516dd09".into())
        ]
    );
    assert_eq!(
        triples(&grown_mask(&x, 1, BD)),
        vec![
            ('B', 274145, "c65831a8".into()),
            ('D', 274129, "f8de7d15".into())
        ]
    );
}

// ---- the root's two forms --------------------------------------------------

#[test]
fn fi_root_form_ms1_entr_accepted_0x02_and_bad_checksum_refused() {
    // Spec §5c L13686–13692: a root is read as its 24 English words or one
    // ms1 string (as `--seeds` reads an ms1 plate, codex32 checksum
    // checked); a `0x02` ms1, another length or any other form is refused
    // (the root-form refusal).
    const FORM: &str = "root 1 is not a 24-word English root (words, or its ms1 string): `mr` takes English roots only";
    let e = root::draws_entropy(Source::Coins, &flips("fi2 root form"), BD).unwrap();
    let plate = root::root_plate_string(&e).unwrap();
    assert_eq!(
        plate,
        ms_codec::encode(ms_codec::Tag::ENTR, &ms_codec::Payload::Entr(e.to_vec())).unwrap()
    );
    assert!(plate.starts_with("ms1"));
    assert_eq!(*root::read_root(1, &plate).unwrap(), *e);
    assert_eq!(*root::read_root(1, &words_of(&e[..])).unwrap(), *e);
    // Over several lines, as the prompt reads it.
    let w = words_of(&e[..]).replacen(' ', "\n", 5);
    assert_eq!(*root::read_root(1, &w).unwrap(), *e);
    // The engraved form, grouped with spaces, upper case.
    let grouped: String = plate
        .to_uppercase()
        .chars()
        .enumerate()
        .flat_map(|(i, c)| [Some(c), (i % 4 == 3).then_some(' ')])
        .flatten()
        .collect();
    assert_eq!(*root::read_root(1, &grouped).unwrap(), *e);
    // A `0x02` ms1 string of the same entropy, English included: refused.
    for language in [0u8, 1] {
        let mnem = ms_codec::encode(
            ms_codec::Tag::ENTR,
            &ms_codec::Payload::Mnem {
                language,
                entropy: e.to_vec(),
            },
        )
        .unwrap();
        let err = root::read_root(1, &mnem).unwrap_err();
        assert!(matches!(err, Error::RootForm(1)), "{err}");
        assert_eq!(err.to_string(), FORM);
    }
    // Another length.
    let short = ms_codec::encode(
        ms_codec::Tag::ENTR,
        &ms_codec::Payload::Entr(e[..16].to_vec()),
    )
    .unwrap();
    assert!(matches!(
        root::read_root(1, &short),
        Err(Error::RootForm(1))
    ));
    let twelve = words_of(&e[..16]);
    assert!(matches!(
        root::read_root(1, &twelve),
        Err(Error::RootForm(1))
    ));
    // Not words of the English list.
    assert!(matches!(root::read_root(1, "zzz"), Err(Error::RootForm(1))));
    // A mistyped ms1 string: refused by its checksum.
    let mut chars: Vec<char> = plate.chars().collect();
    let i = 20;
    chars[i] = if chars[i] == 'q' { 'p' } else { 'q' };
    let typo: String = chars.into_iter().collect();
    let err = root::read_root(1, &typo).unwrap_err();
    assert!(matches!(err, Error::RootMs1 { root: 1, .. }), "{err}");
    assert!(
        err.to_string()
            .starts_with("root 1: the ms1 plate does not verify"),
        "{err}"
    );
}

#[test]
fn fi_root_form_words_bad_checksum_refused() {
    // Spec §5c *Root mode*: a root's 24 English words are a BIP-39
    // mnemonic; a list whose checksum fails is the root-form refusal.
    let e = [0x0bu8; 32];
    let words = bip39::Mnemonic::from_entropy(&e).unwrap().to_string();
    assert_eq!(*root::read_root(1, &words).unwrap(), e);
    // The last word carries 3 entropy bits and the 8 checksum bits:
    // keep the entropy bits, change the checksum.
    let mut w: Vec<&str> = words.split(' ').collect();
    let list = bip39::Language::English.word_list();
    let last = list.iter().position(|x| *x == w[23]).unwrap();
    let wrong = list[(last & !0xff) | ((last + 1) & 0xff)];
    w[23] = wrong;
    let bad = w.join(" ");
    assert!(root::words_entropy(&bad).is_none());
    let err = root::read_root(1, &bad).unwrap_err();
    assert!(matches!(err, Error::RootForm(1)), "{err}");
}

/// codex-mr-root-master (grade M, secret): the root master key `root_master`
/// returns is a type with scoped cleanup (a `Drop`), not a bare `Copy`
/// `Xpriv`.
fn needs_drop_of_ok<T, E>(_: &Result<T, E>) -> bool {
    std::mem::needs_drop::<T>()
}

#[test]
fn fi_root_master_has_scoped_cleanup() {
    let e = [7u8; 32];
    let r = root::root_master(&e, "");
    assert!(
        needs_drop_of_ok(&r),
        "root_master returns a type with no Drop (bare copyable key)"
    );
}

/// codex-mr-root-master: dropping a root master scrubs its chain code and
/// its secret key. The drop runs in place (`ManuallyDrop`), then the same
/// bytes are read back through the wrapper's `Deref`.
#[test]
fn fi_root_master_drop_scrubs_key_and_chain_code() {
    use std::mem::ManuallyDrop;
    let e = [7u8; 32];
    let mut m = ManuallyDrop::new(root::root_master(&e, "").unwrap());
    let key_before = m.private_key.secret_bytes();
    let code_before: [u8; 32] = *m.chain_code.as_ref();
    assert_ne!(code_before, [0u8; 32]);
    // SAFETY: dropped once; the plain-data key is only read back, never dropped again.
    unsafe { ManuallyDrop::drop(&mut m) };
    let code_after: [u8; 32] = *m.chain_code.as_ref();
    assert_eq!(code_after, [0u8; 32], "chain code survived the drop");
    assert_ne!(
        m.private_key.secret_bytes(),
        key_before,
        "secret key survived the drop"
    );
}
