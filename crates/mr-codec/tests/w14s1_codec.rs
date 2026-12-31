//! W-14 stage 1's codec rows (TRACE section "W-14, stage 1: derivation and
//! record grammar (spec)"): walk 2b through `mr_codec::bip85` (spec §5c
//! *Root mode*, *Walk 2b*, and its vectors) and the horizon's high bit
//! through `mr_codec::header` and the corpus (spec §3 *Horizon*, *Reserved
//! flags*). Each test is named as its TRACE row; every vector value is the
//! spec's, as §5c prints it.
//!
//! No root is typed here as words: each is built from its published entropy
//! or draws, so the repo's letter-A scan (`fi2_scan.rs` in the CLI tests)
//! finds no phrase in this file.

use crate::fj1_codec as f;
use crate::m4_common::{MaskRows, Raw, base, dec, enc};

use bitcoin::bip32::Xpriv;
use mr_codec::bip85::{self, ChainLink, GROWN_BASE, GROWN_WINDOW, GrownMiss};
use mr_codec::header::{self, Header, PresetOnly, card_flag};
use mr_codec::layout::VERSION_BITS;
use mr_codec::root::{self, Source};
use mr_codec::seeds::{letter_of, mask_of};
use mr_codec::{Error, Network};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

/// BIP-85's test master key (bitcoin/bips `bip-0085.mediawiki`, "Test
/// vectors").
const A_BIP85_XPRV: &str = "xprv9s21ZrQH143K2LBWUUQRFXhucrQqBpKdRRxNVq2zBqsx8HVqFk2uYo8kmbaLLHRdqtQpUm98uKfu3vca1LqdGhUtyoFnCNkfmXRyPXLjbKb";

/// The header bits before the card flags: the version and the chunk flag.
const A_VB: usize = VERSION_BITS as usize + 1;

/// Mask {B, D}.
const A_BD: u16 = 0x5000;
/// Mask {B … H}.
const A_BH: u16 = 0x7f00;
/// Mask {B … P}.
const A_FULL: u16 = 0x7fff;

/// A letter's number, `B` = 1 … `P` = 15.
fn a_letter(c: char) -> u8 {
    c as u8 - b'A'
}

fn a_words(entropy: &[u8]) -> String {
    bip39::Mnemonic::from_entropy(entropy).unwrap().to_string()
}

/// The master key of `entropy`'s 24 words with `passphrase`, built here with
/// the `bip39` crate (not through `mr_codec`).
fn a_master(entropy: &[u8], passphrase: &str) -> Xpriv {
    let m = bip39::Mnemonic::from_entropy(entropy).unwrap();
    Xpriv::new_master(bitcoin::NetworkKind::Main, &m.to_seed(passphrase)).unwrap()
}

fn a_fp(x: &Xpriv) -> String {
    x.fingerprint(&bitcoin::secp256k1::Secp256k1::new())
        .to_string()
}

/// A zero-tail root's entropy: letter A, `mask`, 237 zero bits.
fn a_zero_tail(mask: u16) -> Vec<u8> {
    let mut e = vec![0u8; 32];
    let m = u32::from(mask) << 5; // bits 4–18 of the first 3 bytes
    e[0] = (m >> 16) as u8;
    e[1] = (m >> 8) as u8;
    e[2] = m as u8;
    e
}

/// `(letter, index, fingerprint)` of one child.
fn a_triple(l: &ChainLink) -> (char, u32, String) {
    (
        (b'A' + l.letter) as char,
        l.index,
        l.fingerprint.to_string(),
    )
}

/// Walk 2b over every letter of `mask`, B first, one `grown()` per letter.
fn a_grown_mask(x: &Xpriv, coin: u32, mask: u16) -> Vec<(char, u32, String)> {
    (1u8..=15)
        .filter(|l| (mask >> (15 - l)) & 1 == 1)
        .map(|l| a_triple(&bip85::grown(x, coin, l).unwrap()))
        .collect()
}

/// §5c's "letter index child-fingerprint" list as triples.
fn a_list(s: &str) -> Vec<(char, u32, String)> {
    s.split(", ")
        .map(|t| {
            let p: Vec<&str> = t.split(' ').collect();
            assert_eq!(p.len(), 3, "{t}");
            (
                p[0].chars().next().unwrap(),
                p[1].parse().unwrap(),
                p[2].to_owned(),
            )
        })
        .collect()
}

/// The first index from `from` whose BIP-85 24-word child has `letter`,
/// found by a scan written here from BIP-85 L117 (`bip85::bip39_entropy`,
/// the child's entropy; its letter is the top 4 bits), not by `grown`.
fn a_scan(x: &Xpriv, from: u32, letter: u8) -> u32 {
    (from..)
        .find(|&i| letter_of(&bip85::bip39_entropy(x, 24, i).unwrap()) == letter)
        .unwrap()
}

/// 5-bit symbols of a bit string (its length a multiple of 5).
fn a_symbols(bits: &str) -> Vec<u8> {
    assert_eq!(bits.len() % 5, 0);
    bits.as_bytes()
        .chunks(5)
        .map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 2).unwrap())
        .collect()
}

const A_TOO_SMALL: &str = "years is refused: absent means 10, so a written horizon is 11 to 63";

// ---- walk 2b ---------------------------------------------------------------

#[test]
fn w14s1_grown_bip85_test_xprv_every_letter() {
    // Spec §5c *Walk 2b* unit vector (1).
    let x: Xpriv = A_BIP85_XPRV.parse().unwrap();
    assert_eq!(a_fp(&x), "627ef3a6");
    assert_eq!(
        a_grown_mask(&x, 0, A_FULL),
        a_list(
            "B 270052 0060911c, C 270036 2ed771e8, D 270034 e72fb294, E 270032 8c958bf0, F 270058 03efafa4, G 270030 7250b3cc, H 270033 38ef66be, I 270031 a0d9bb54, J 270038 3c9f2470, K 270076 a75fa7c0, L 270042 283cda80, M 270028 1c09d0e7, N 270075 c67542a6, O 270029 be49944c, P 270041 7b8eaf94"
        )
    );
    // M at the base itself, the inclusive edge.
    assert_eq!(
        bip85::grown(&x, 0, a_letter('M')).unwrap().index,
        GROWN_BASE
    );
    assert_eq!(
        a_grown_mask(&x, 1, A_FULL),
        a_list(
            "B 274141 e7eabea9, C 274132 892d4063, D 274127 d0f1d045, E 274145 9b2e46b9, F 274131 f7a4008f, G 274149 fe3a3761, H 274158 86369df5, I 274155 ed4e29e2, J 274126 ce5aaa7e, K 274130 5ce290d9, L 274129 df2625b0, M 274143 0b121375, N 274150 1a241143, O 274128 c9083eff, P 274166 93932358"
        )
    );
}

#[test]
fn w14s1_grown_abandon_art_every_letter() {
    // Spec §5c *Walk 2b* unit vector (2): `abandon ×23 art`, the all-zero
    // entropy (word 24, `art`, its checksum); mask 0.
    let e = vec![0u8; 32];
    assert_eq!(a_words(&e), format!("{} art", ["abandon"; 23].join(" ")));
    assert_eq!(mask_of(&e), 0);
    let x = a_master(&e, "");
    assert_eq!(a_fp(&x), "5436d724");
    assert_eq!(
        a_grown_mask(&x, 0, A_FULL),
        a_list(
            "B 270028 df53676e, C 270040 ec4b328e, D 270035 8ad1ba40, E 270045 f3544cdf, F 270031 3e09ad09, G 270041 deff01ef, H 270033 f88023e3, I 270037 755b7b5a, J 270030 48340f78, K 270042 dce1c97a, L 270039 140ef746, M 270034 e1de554e, N 270043 de1b4a46, O 270032 2ebcf2a0, P 270081 b4c665be"
        )
    );
    assert_eq!(
        a_grown_mask(&x, 1, A_FULL),
        a_list(
            "B 274135 9a34e2e5, C 274131 4381fa74, D 274130 15bca149, E 274149 032d9212, F 274128 bf3a994b, G 274171 3703f98a, H 274132 bb6a5a47, I 274150 3ab465be, J 274126 30fae46a, K 274158 f33d7a23, L 274127 97c4d32b, M 274133 d28eb6d0, N 274134 e2506e9a, O 274151 93dcaa30, P 274125 c4cf0002"
        )
    );
}

#[test]
fn w14s1_grown_every_letter_starts_at_base() {
    // Spec §5c *Walk 2b*: "every letter's search starts at BASE(coin)".
    let x = a_master(&a_zero_tail(A_BD), "");
    let d = a_letter('D');
    // D alone, before any B.
    let alone = bip85::grown(&x, 0, d).unwrap();
    assert_eq!(a_triple(&alone), ('D', 270045, "aad17b2f".into()));
    // B first, then D: the same D.
    let b = bip85::grown(&x, 0, a_letter('B')).unwrap();
    assert_eq!(b.index, 270081);
    let after = bip85::grown(&x, 0, d).unwrap();
    assert_eq!(a_triple(&after), a_triple(&alone));
    assert_eq!(*after.words, *alone.words);
    // The first index from the base whose child has letter D, by a scan
    // that does not call `grown`.
    assert_eq!(a_scan(&x, GROWN_BASE, d), 270045);
    // The zero-tail {B … H} root's F on coin 1: the base itself.
    let x = a_master(&a_zero_tail(A_BH), "");
    let fl = bip85::grown(&x, 1, a_letter('F')).unwrap();
    assert_eq!(fl.index, 274124);
    assert_eq!(fl.index, GROWN_BASE + GROWN_WINDOW);
    assert_eq!(fl.index, root::base(1));
}

#[test]
fn w14s1_grown_misses_spend_index() {
    // Spec §5c *Walk 2b*: "a miss spends its index". The zero-tail {B, D}
    // root, coin 0: D at 270045, B at 270081.
    let x = a_master(&a_zero_tail(A_BD), "");
    let d = a_letter('D');
    let none = |_: u32| None;
    assert_eq!(
        bip85::grown_probe(&x, 0, d, GROWN_WINDOW, &none)
            .unwrap()
            .index,
        270045
    );
    // D's next index with letter D after 270045, by the scan.
    let next = a_scan(&x, 270046, d);
    for kind in [GrownMiss::KeyInvalid, GrownMiss::MasterInvalid] {
        let miss = |i: u32| (i == 270045).then_some(kind);
        assert_eq!(
            bip85::grown_probe(&x, 0, d, GROWN_WINDOW, &miss)
                .unwrap()
                .index,
            next,
            "{kind:?}"
        );
        // A window ending at `next` finds it; one index shorter refuses T3g.
        let w = next - GROWN_BASE + 1;
        assert_eq!(
            bip85::grown_probe(&x, 0, d, w, &miss).unwrap().index,
            next,
            "{kind:?}"
        );
        let e = bip85::grown_probe(&x, 0, d, w - 1, &miss).unwrap_err();
        assert_eq!(
            e,
            Error::GrownWindowExhausted {
                root: 1,
                last: next - 1,
                letter: 'D'
            },
            "{kind:?}"
        );
        // A miss at B's index leaves D where it is.
        let at_b = |i: u32| (i == 270081).then_some(kind);
        assert_eq!(
            bip85::grown_probe(&x, 0, d, GROWN_WINDOW, &at_b)
                .unwrap()
                .index,
            270045,
            "{kind:?}"
        );
    }
}

#[test]
fn w14s1_grown_t3g_window_exhausted() {
    // Spec §5c *Walk 2b*: T3g, "root <n>'s grown window passes index
    // <b+4095> without letter <L>". The BIP-85 test xprv, coin 0: K at
    // 270076 = base + 48 is the last letter found.
    let x: Xpriv = A_BIP85_XPRV.parse().unwrap();
    let none = |_: u32| None;
    for l in 1u8..=15 {
        let full = bip85::grown(&x, 0, l).unwrap().index;
        assert_eq!(
            bip85::grown_probe(&x, 0, l, 49, &none).unwrap().index,
            full,
            "window 49, letter {l}"
        );
        let r = bip85::grown_probe(&x, 0, l, 48, &none);
        if l == a_letter('K') {
            let e = r.unwrap_err();
            assert_eq!(
                e,
                Error::GrownWindowExhausted {
                    root: 1,
                    last: 270075,
                    letter: 'K'
                }
            );
            assert_eq!(
                e.to_string(),
                "root 1's grown window passes index 270075 without letter K"
            );
        } else {
            assert_eq!(r.unwrap().index, full, "window 48, letter {l}");
        }
    }
    // Coin 1, a window of 1: B is not at 274124.
    let e = bip85::grown_probe(&x, 1, a_letter('B'), 1, &none).unwrap_err();
    assert_eq!(
        e.to_string(),
        "root 1's grown window passes index 274124 without letter B"
    );
    assert_eq!(
        e.for_root(2).to_string(),
        "root 2's grown window passes index 274124 without letter B"
    );
}

#[test]
fn w14s1_grown_g18_coin_refused() {
    // Spec §5c *Walk 2b*: G18, "coin <c> has no grown window: mr grows seeds
    // for coin 0 (mainnet) and coin 1 (signet, testnet, regtest) only".
    let x: Xpriv = A_BIP85_XPRV.parse().unwrap();
    let none = |_: u32| None;
    for c in [2u32, 3] {
        let e = bip85::grown(&x, c, a_letter('B')).unwrap_err();
        assert_eq!(e, Error::GrownCoin(c));
        assert_eq!(
            e.to_string(),
            format!(
                "coin {c} has no grown window: mr grows seeds for coin 0 (mainnet) and coin 1 (signet, testnet, regtest) only"
            )
        );
        assert_eq!(
            bip85::grown_probe(&x, c, a_letter('B'), GROWN_WINDOW, &none).unwrap_err(),
            Error::GrownCoin(c)
        );
    }
    // `Network` gives coin 0 or 1 only, so no verb meets G18.
    for (n, c) in [
        (Network::Main, 0),
        (Network::Signet, 1),
        (Network::Testnet, 1),
        (Network::Regtest, 1),
    ] {
        assert_eq!(root::coin(n), c, "{n:?}");
    }
    // A letter outside 1 … 15, or a window of 0 (plan decision, review r1
    // N4).
    let bad =
        Error::Bip85("a grown letter is B to P (1 to 15), and a window at least one index".into());
    for l in [0u8, 16] {
        assert_eq!(bip85::grown(&x, 0, l).unwrap_err(), bad, "letter {l}");
        assert_eq!(
            bip85::grown_probe(&x, 1, l, GROWN_WINDOW, &none).unwrap_err(),
            bad,
            "letter {l}"
        );
    }
    assert_eq!(
        bip85::grown_probe(&x, 0, a_letter('B'), 0, &none).unwrap_err(),
        bad
    );
}

#[test]
fn w14s1_mask_reading_bd_walk2b() {
    // Spec §5c *The letter mask*: mask {B, D} = 0x5000, entropy 0a00…00.
    let e = a_zero_tail(A_BD);
    assert_eq!(e[0], 0x0a);
    assert!(e[1..].iter().all(|b| *b == 0));
    assert_eq!(
        a_words(&e),
        format!("anxiety {} actual", ["abandon"; 22].join(" "))
    );
    let x = a_master(&e, "");
    assert_eq!(a_fp(&x), "e99e4776");
    assert_eq!(
        a_grown_mask(&x, 0, mask_of(&e)),
        a_list("B 270081 c8ebb7a4, D 270045 aad17b2f")
    );
    assert_eq!(
        a_grown_mask(&x, 1, mask_of(&e)),
        a_list("B 274150 f7df795e, D 274126 a019e1fc")
    );
}

#[test]
fn w14s1_mask_reading_b_to_h_walk2b() {
    // Spec §5c *The letter mask*: mask {B … H} = 0x7f00.
    let e = a_zero_tail(A_BH);
    assert_eq!(mask_of(&e), A_BH);
    assert_eq!(
        a_words(&e),
        format!("avocado {} awful", ["abandon"; 22].join(" "))
    );
    let x = a_master(&e, "");
    assert_eq!(a_fp(&x), "35086045");
    assert_eq!(
        a_grown_mask(&x, 0, A_BH),
        a_list(
            "B 270059 edf4d585, C 270063 3bb9a13d, D 270034 0c439bc3, E 270043 a03b7fac, F 270038 5808d2f6, G 270031 89058b16, H 270042 30683f6d"
        )
    );
    assert_eq!(
        a_grown_mask(&x, 1, A_BH),
        a_list(
            "B 274125 f3a6e61a, C 274145 d7db3e82, D 274128 73a13099, E 274140 fd0e2aee, F 274124 def5f257, G 274148 23f8adb9, H 274170 3954c284"
        )
    );
}

#[test]
fn w14s1_mask_reading_b_to_p_walk2b() {
    // Spec §5c *The letter mask*: mask {B … P} = 0x7fff.
    let e = a_zero_tail(A_FULL);
    assert_eq!(mask_of(&e), A_FULL);
    assert_eq!(
        a_words(&e),
        format!("avocado yellow {} apart", ["abandon"; 21].join(" "))
    );
    let x = a_master(&e, "");
    assert_eq!(a_fp(&x), "919d98ca");
    assert_eq!(
        a_grown_mask(&x, 0, A_FULL),
        a_list(
            "B 270058 3d5b4c4b, C 270039 5a106fc8, D 270041 73d7812a, E 270029 9733e67d, F 270037 3c41afef, G 270033 94f46238, H 270036 1ad1868d, I 270038 6e65f2b5, J 270040 b9b773af, K 270055 b5d452db, L 270034 e5f6defb, M 270028 8316751f, N 270035 3fbd5a1e, O 270032 e62342f5, P 270052 4073cda3"
        )
    );
    assert_eq!(
        a_grown_mask(&x, 1, A_FULL),
        a_list(
            "B 274131 9deb8263, C 274158 c40b4ca1, D 274128 80f29fb0, E 274159 21a4f1ce, F 274216 421e1cb8, G 274142 5ab647fe, H 274152 0a2152b3, I 274141 3c463182, J 274147 f9bbf996, K 274130 c8b34a61, L 274138 c0b413d1, M 274126 3435835b, N 274140 923514c1, O 274124 fff7a19b, P 274132 41468f61"
        )
    );
}

/// The spec's coins draws: 237 flips, flip i = i mod 2 (T H T H …).
fn a_coins() -> String {
    (0..237)
        .map(|i| if i % 2 == 1 { 'H' } else { 'T' })
        .collect()
}

/// The spec's dice draws: 99 rolls, `123456 ×16` then `123`.
fn a_dice() -> String {
    format!("{}123", "123456".repeat(16))
}

/// The spec's pills draws: the BIP-39 English list's first 22 words.
fn a_pills() -> String {
    mr_codec::seeds::SeedLanguage::English.words()[..22].join(" ")
}

#[test]
fn w14s1_root_source_coins_walk2b() {
    // Spec §5c *Entropy for a root*, `--from coins`, mask {B, D}.
    let e = root::draws_entropy(Source::Coins, &a_coins(), A_BD).unwrap();
    let x = root::root_master(&e, "").unwrap();
    assert_eq!(a_fp(&x), "67db4865");
    assert_eq!(
        a_grown_mask(&x, 0, A_BD),
        a_list("B 270060 40e06d27, D 270032 42c7e1c0")
    );
    assert_eq!(
        a_grown_mask(&x, 1, A_BD),
        a_list("B 274186 0cb706c7, D 274155 5c29f446")
    );
}

#[test]
fn w14s1_root_source_dice_walk2b() {
    // Spec §5c *Entropy for a root*, `--from dice`, mask {B, D}: "each D as
    // fold I's chain gave it: no D lies before B's index".
    let e = root::draws_entropy(Source::Dice, &a_dice(), A_BD).unwrap();
    let x = root::root_master(&e, "").unwrap();
    assert_eq!(a_fp(&x), "432124d8");
    assert_eq!(
        a_grown_mask(&x, 0, A_BD),
        a_list("B 270035 61a31759, D 270052 16d7c917")
    );
    assert_eq!(
        a_grown_mask(&x, 1, A_BD),
        a_list("B 274127 d5576a9e, D 274162 07583433")
    );
}

#[test]
fn w14s1_root_source_pills_walk2b() {
    // Spec §5c *Entropy for a root*, `--from pills`: mask {B, D}, then the
    // same 22 draws with `--letters B,C,D,E,F,G,H`.
    let e = root::draws_entropy(Source::Pills, &a_pills(), A_BD).unwrap();
    let x = root::root_master(&e, "").unwrap();
    assert_eq!(a_fp(&x), "7a39df0e");
    assert_eq!(
        a_grown_mask(&x, 0, A_BD),
        a_list("B 270037 5c91eaeb, D 270028 a916280f")
    );
    assert_eq!(
        a_grown_mask(&x, 1, A_BD),
        a_list("B 274132 bb0aa54e, D 274129 46a4e342")
    );
    let e = root::draws_entropy(Source::Pills, &a_pills(), A_BH).unwrap();
    let x = root::root_master(&e, "").unwrap();
    assert_eq!(a_fp(&x), "128017c0");
    assert_eq!(
        a_grown_mask(&x, 0, A_BH),
        a_list(
            "B 270043 8c6cf00c, C 270051 68fff2c8, D 270041 d1308582, E 270055 5207b522, F 270039 4dce373d, G 270042 cea85f2b, H 270031 7efcf7b0"
        )
    );
    assert_eq!(
        a_grown_mask(&x, 1, A_BH),
        a_list(
            "B 274152 d572f94b, C 274144 0a307de7, D 274137 4e7eb7f3, E 274136 a05cc44f, F 274127 62241dd4, G 274138 ff780f30, H 274133 17a6f610"
        )
    );
}

#[test]
fn w14s1_root_passphrase_trezor_walk2b() {
    // Spec §5c *Passphrases*: the dice root (mask {B, D}) with `TREZOR`.
    let e = root::draws_entropy(Source::Dice, &a_dice(), A_BD).unwrap();
    let x = root::root_master(&e, "TREZOR").unwrap();
    assert_eq!(a_fp(&x), "a80f1dc9");
    assert_eq!(
        a_grown_mask(&x, 0, A_BD),
        a_list("B 270036 73577dbe, D 270028 7516dd09")
    );
    assert_eq!(
        a_grown_mask(&x, 1, A_BD),
        a_list("B 274145 c65831a8, D 274129 f8de7d15")
    );
}

// ---- the horizon's high bit ------------------------------------------------

#[test]
fn w14s1_hdr_horizon_six_bits() {
    // Spec §3 *Horizon*: "its 5 low bits are written first, as before, then
    // its high bit".
    for y in 11u8..=63 {
        let h = Header {
            horizon: Some(y),
            ..base()
        };
        let s = enc(&h).to_bit_string();
        // After the version and the 8 card flags.
        let six = &s[A_VB + 8..A_VB + 14];
        assert_eq!(six, format!("{:05b}{}", y & 31, y >> 5), "{y}");
        assert_eq!(
            dec(&enc(&h).to_symbols()).unwrap().header.horizon,
            Some(y),
            "{y}"
        );
        if y <= 31 {
            // Fold I's 6 bits: y in 5 bits, then the floor flag 0.
            assert_eq!(six, format!("{y:05b}0"), "{y}");
        }
    }
    let e = Header {
        horizon: Some(64),
        ..base()
    }
    .encode(&MaskRows)
    .unwrap_err();
    assert_eq!(
        e,
        Error::HeaderEncode("horizon 64 does not fit 6 bits".into())
    );
    assert!(
        e.to_string().contains("horizon 64 does not fit 6 bits"),
        "{e}"
    );
}

#[test]
fn w14s1_hdr_horizon_too_small_after_high_bit() {
    // Spec §3 *Horizon*: "a value of 0 … 10 is refused, once both parts are
    // read".
    for y in [0u64, 10] {
        let raw = Raw {
            horizon: Some((y, false)),
            ..Raw::default()
        };
        let e = raw.decode().unwrap_err();
        assert_eq!(e, Error::HorizonTooSmall(y as u8));
        assert_eq!(e.to_string(), format!("a horizon of {y} {A_TOO_SMALL}"));
        let raw = Raw {
            horizon: Some((y, true)),
            ..Raw::default()
        };
        assert_eq!(
            raw.decode().unwrap().header.horizon,
            Some(y as u8 + 32),
            "{y} with the high bit"
        );
    }
    // Version 1, chunk flag 0, and only the horizon flag set.
    let head = format!(
        "{}{}",
        "000010",
        (0..8)
            .map(|i| if i == card_flag::HORIZON { '1' } else { '0' })
            .collect::<String>()
    );
    // 3 symbols: cut inside the 5 low bits, whatever its bit of them holds.
    for low in 0..2u8 {
        let bits = format!("{head}{low:01b}");
        assert_eq!(bits.len(), 15);
        let e = dec(&a_symbols(&bits)).unwrap_err();
        assert_eq!(e, Error::HeaderTruncated("horizon"), "{bits}");
        assert_eq!(
            e.to_string(),
            "the card header ends inside its horizon field"
        );
    }
    // 4 symbols: 5 low bits 10 and the high bit 0: a horizon of 10.
    let bits = format!("{head}010100");
    assert_eq!(bits.len(), 20);
    let e = dec(&a_symbols(&bits)).unwrap_err();
    assert_eq!(e, Error::HorizonTooSmall(10));
    assert_eq!(e.to_string(), format!("a horizon of 10 {A_TOO_SMALL}"));
}

#[test]
fn w14s1_hdr_no_floor_refusal() {
    // Spec §3 *Reserved flags*: the bit after the horizon's 5 low bits is
    // the horizon's high bit; "No refusal reads it".
    let raw = Raw {
        horizon: Some((20, true)),
        ..Raw::default()
    };
    assert_eq!(raw.decode().unwrap().header.horizon, Some(52));
    // Canonical rule 1 refuses only both link flags: the bit set on a
    // successor and an addendum decodes as horizon 52; on N, a first card
    // with no epoch axis, the header decodes and the payload's horizon rule
    // refuses it, the bit set as clear.
    let mut s = f::spec("N");
    s.horizon = Some(20);
    let clear = s.decode(&f::payloads("N")).unwrap_err();
    assert_eq!(clear, Error::HorizonNoEpochAxis);
    s.floor = true;
    assert_eq!(s.decode(&f::payloads("N")).unwrap_err(), clear);
    for n in ["S", "A"] {
        let mut s = f::spec(n);
        s.horizon = Some(20);
        s.floor = true;
        assert_eq!(
            s.decode(&f::payloads(n))
                .unwrap_or_else(|e| panic!("{n}: {e}"))
                .header
                .horizon,
            Some(52),
            "{n}"
        );
    }
    let mut s = f::spec("S");
    s.addendum_flag = Some(true);
    s.horizon = Some(20);
    s.floor = true;
    f::refused(
        s.decode(&f::payloads("S")),
        Error::SuccessorAndAddendum,
        "malformed: the successor and addendum flags are both set",
    );
    // The horizon is outside the set id's preimage: horizon 52 and horizon
    // 20 give one set id, two digests.
    let card = |high: bool| {
        let mut s = f::spec("S");
        s.horizon = Some(20);
        s.floor = high;
        s.decode(&f::payloads("S")).unwrap()
    };
    let (c20, c52) = (card(false), card(true));
    assert_eq!(c20.header.horizon, Some(20));
    assert_eq!(c52.header.horizon, Some(52));
    assert_eq!(c52.set_id(), c20.set_id());
    assert_ne!(c52.digest(), c20.digest());
}

#[test]
fn w14s1_hdr_horizon_vectors() {
    // Spec §3 *Horizon*: "a valid card of horizon 52 (before W-14 stage 1
    // the floor-flag vector, refused as malformed)"; 42 and 63 decoded; 10
    // refused.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let read = |n: &str| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(dir.join(format!("{n}.json"))).unwrap())
            .unwrap()
    };
    let decode = |n: &str| {
        let syms: Vec<u8> = read(n)["symbols"]
            .as_str()
            .unwrap()
            .chars()
            .map(|c| mr_codec::codex32::ALPHABET.find(c).unwrap() as u8)
            .collect();
        header::decode(&syms, &PresetOnly)
    };
    for (n, y) in [
        ("m4_hdr_vec_horizon_52_high_bit", 52u8),
        ("m4_hdr_vec_horizon_42_high_bit", 42),
        ("m4_hdr_vec_horizon_63", 63),
    ] {
        assert_eq!(decode(n).unwrap().header.horizon, Some(y), "{n}");
        assert_eq!(read(n)["decode"]["ok"], true, "{n}");
        assert_eq!(read(n)["decode"]["header"]["horizon"], y, "{n}");
    }
    let n = "m4_hdr_vec_horizon_10_refused";
    let e = decode(n).unwrap_err();
    assert_eq!(e, Error::HorizonTooSmall(10));
    let text = format!("a horizon of 10 {A_TOO_SMALL}");
    assert_eq!(e.to_string(), text);
    assert_eq!(read(n)["decode"]["refusal"], text.as_str());
    // The manifest names these four and no floor-flag vector; so does the
    // corpus the build writes.
    let manifest = read("manifest");
    let names: Vec<&str> = manifest["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["name"].as_str().unwrap())
        .collect();
    let built: Vec<&str> = mr_codec::corpus_m4::vectors()
        .iter()
        .map(|v| v.name)
        .collect();
    for n in [
        "m4_hdr_vec_horizon_52_high_bit",
        "m4_hdr_vec_horizon_42_high_bit",
        "m4_hdr_vec_horizon_63",
        "m4_hdr_vec_horizon_10_refused",
    ] {
        assert!(names.contains(&n), "manifest lacks {n}");
        assert!(built.contains(&n), "corpus_m4 lacks {n}");
    }
    assert!(!names.contains(&"m4_hdr_vec_floor_flag_refused"));
    assert!(!built.contains(&"m4_hdr_vec_floor_flag_refused"));
}

#[test]
fn w14s1_hdr_cards_unchanged_at_31_or_less() {
    // Spec §3 *Horizon*: "a value of 31 or less writes the same 6 bits as
    // before W-14 (high bit 0), so no card made before changes". Every file
    // of the corpus but the four horizon vectors, the floor-flag vector, the
    // manifest, the two identity files (walk 2b's) and the files a W-14
    // stage 2 golden commit re-derives (`STAGE2`, below) is byte-identical to
    // its file at the base `96fcc847` (spec PR 112). No `STAGE2` file holds
    // a card string or header bits, so every card and every header of the
    // corpus stays byte-pinned (architect w14s2-stop1).
    const EXCEPT: [&str; 8] = [
        "m4_hdr_vec_horizon_52_high_bit.json",
        "m4_hdr_vec_horizon_42_high_bit.json",
        "m4_hdr_vec_horizon_63.json",
        "m4_hdr_vec_horizon_10_refused.json",
        "m4_hdr_vec_floor_flag_refused.json",
        "manifest.json",
        "fold_i_identity.json",
        "fold_j1_identity.json",
    ];
    // The files W-14 stage 2's golden commits re-derive with `mr vectors
    // --out` (the date band, the default delta, the role texts, the refuges
    // block): sorted by name; each is a refusal, guard or kit-note vector and
    // holds no card string and no header bits (checked below). Step 1's five,
    // then each later golden commit's (architect w14s2-stop1), then the ms1
    // refusal whose remedy item T re-pinned (`ms repair --ms1 -`).
    const STAGE2: [&str; 23] = [
        "m10a_c1_vec_creator_ABH.json",
        "m10a_c1_vec_creator_only_2of3.json",
        "m10a_c1_vec_partial_keyed.json",
        "m10a_c1_vec_same_seed_multi2_not_survivable.json",
        "m10a_hot_vec_no_cold_owner_key.json",
        "m10a_hot_vec_parent_own_letter.json",
        "m10a_kit_vec_card_length.json",
        "m10a_kit_vec_heir_older2400_passes.json",
        "m10a_kit_vec_hot_branch_after1300000.json",
        "m10a_kit_vec_or_i_older5000.json",
        "m10a_kit_vec_owner_heir_hot_every_seat.json",
        "m10a_kit_vec_r21i3_hot_kit.json",
        "m10a_kit_vec_roles_basic.json",
        "m10a_refuse_listed_fingerprint_no_seat.json",
        "m10a_refuse_ms1_corrupted.json",
        "m10a_refuse_no_creator.json",
        "m10a_refuse_role_duplicate.json",
        "m10a_refuse_role_grammar.json",
        "m10a_refuse_role_letters_mandatory.json",
        "m9_guard_vec_ownwallet_exact_decision.json",
        "m9_guard_vec_ownwallet_narrow_interval.json",
        "m9_guard_vec_separator_fixtures.json",
        "m9_guard_vec_transposed_units.json",
    ];
    // The four hot/cold refusal vectors whose "after <W>" the E88 build
    // regenerates (spec §17, errata E88: each holds one block wait in its
    // refusal text): left out of the hash like `STAGE2` and checked by the
    // same guard. The two `m10a_kit_vec_*` files E88 also regenerates are in
    // `STAGE2` already.
    const E88: [&str; 4] = [
        "m10a_hotcold_vec_or_d_pkh_older144_refused.json",
        "m10a_hotcold_vec_sigma_in_both_refused.json",
        "m10a_hotcold_vec_thresh_same_seed_refused.json",
        "m10a_hotcold_vec_time_older2016_tie_refused.json",
    ];
    // The two deadline-at-the-tip vectors the E90 build regenerates (a height
    // deadline equal to the tip is past): left out of the hash like `E88`
    // and checked by the same guard.
    const E90: [&str; 2] = [
        "m9_guard_vec_deadline_at_tip_lead0.json",
        "m9_guard_vec_deadline_at_tip_lead30.json",
    ];
    // The two seating vectors the E98 build regenerates (the (a0) refusal
    // text gains a clause: spec §5c (a0), errata E98): left out of the hash
    // like `E88` and `E90`; their refusal text is pinned by the corpus
    // replay tests.
    const E98: [&str; 2] = [
        "m10a_refuse_seat_keyed_mismatch.json",
        "m10a_seat_vec_a0_keyed_card.json",
    ];
    // The two vectors the E104 build touches (the K-of-N ms1 share refusal's
    // text becomes the runnable command's: spec §1a, errata E104; and the
    // new index-`s` refusal vector): left out of the hash like `E98`; their
    // refusal text is pinned by the corpus replay tests.
    const E104: [&str; 2] = [
        "m10a_refuse_ms1_secret_share.json",
        "m10a_refuse_ms1_share.json",
    ];
    // The eight vectors errata E105 re-derives (the exit-code spec: the
    // `repair` exit field and an incomplete set's repair, and their notes):
    // left out of the hash above, and pinned by `E105_BASE` below with their
    // `repair` and `note` stripped, so no card string or header changes.
    const E105: [&str; 8] = [
        "m2_repair_vec_pos2.json",
        "m2_str_vec_valid16.json",
        "m8_chunk_vec_index_gap_refused.json",
        "m8_chunk_vec_missing_last_refused.json",
        "m8_chunk_vec_pad_extra_byte_refused.json",
        "m8_chunk_vec_reassembled_version7_unknown.json",
        "m8_chunk_vec_repair_corrected.json",
        "m8_chunk_vec_repair_index_gap_refused.json",
    ];
    // The three seating refusal vectors whose text the read-verbs build
    // regenerates (spec section 18 item 4: the fingerprint clause; the fourth
    // vector it changes, `m10a_seat_vec_a0_keyed_card.json`, is in `E98`):
    // left out of the hash like `E98`; their refusal text is pinned by the
    // corpus replay tests. The hash over the other 401 files, measured at
    // origin/master over its own files by the same rule, equals this tree's.
    const PP_RV: [&str; 3] = [
        "m10a_refuse_seat_keyed_needs_fingerprint.json",
        "m10a_refuse_seat_no_fingerprint_match.json",
        "m10a_refuse_seat_seed_plate_disagree.json",
    ];
    // The seven seating vectors whose mk1 plates errata E153 makes again (a
    // plate names a wallet, not a template): left out of the hash and checked
    // by the same guard, so no card is in them; the corpus replay tests pin
    // their text. `m10a_refuse_stub_mismatch.json` is gone with its refusal.
    const E153: [&str; 7] = [
        "m10a_refuse_duplicate_key.json",
        "m10a_refuse_record_in_export.json",
        "m10a_refuse_record_supplies_no_key.json",
        "m10a_refuse_seat_fingerprint_over_letter.json",
        "m10a_refuse_seating_rule_surplus.json",
        "m10a_seat_vec_a0_shared_path.json",
        "m10a_seat_vec_plate_fingerprint_differs.json",
    ];
    // The three cost vectors whose lines name a path by its quorum since
    // 2026-12-25: left out of the hash like `PP_RV`; their text is pinned by
    // the corpus replay tests, and they hold no card string.
    const COST: [&str; 3] = [
        "m9_cost_vec_b5.json",
        "m9_cost_vec_thresh.json",
        "m9_cost_vec_tiers.json",
    ];
    // The two vectors whose md1 refusal errata E164 words again: hashed with
    // the words it had before, so every other byte of them stays pinned.
    const E164: [&str; 2] = [
        "m3_eval_vec_liana_00_64_65.json",
        "m3_render_vec_liana_c_ge2.json",
    ];
    const E164_NOW: &str = "only member (0, 0) of a card that is no addendum has an md1 card";
    const E164_BEFORE: &str = "only member (0, 0) of this set has an md1 card";
    // Measured at the base with `git show 96fcc847:<path>` over every file
    // `git ls-tree --name-only 96fcc847 crates/mr-codec/tests/vectors/`
    // lists but EXCEPT and STAGE2 (414 files), sorted by name, each hashed as
    // `name + "\n" + bytes` in turn (plan decision, review r1 M6): `python3
    // -I design/w14-tools/corpus_base.py <EXCEPT's names> <STAGE2's names>`.
    // Item T: 413 files, the same hash over efcfd124's files with
    // `m10a_refuse_ms1_corrupted.json` left out too. E88: 409 files, the same
    // rule's hash with the four `E88` files left out too (the same at the
    // base and after E88). E98: 405 files, the same rule's hash with the two
    // `E98` files left out too (independent of their text). E104: 404 files,
    // the same rule's hash with the two `E104` files left out too (the new
    // file is not at the base; the other is one of the 405). Measured at
    // origin/master e9789e446 over its 404 files by the same rule, equal to the
    // hash of this tree's 404 (the two earlier hashes were over 405 files).
    // E105: 396 files, the same rule's hash with the eight `E105` files left
    // out too, measured over 5f60b0a61's files and equal to this tree's. Read
    // verbs (spec section 18 item 4): 393 files, the same rule's hash with the
    // three `PP_RV` files left out too, measured at origin/master e1ac3d9c2
    // and at the PR base 25051a06 by the same rule (the hash is the same
    // over both and over this tree's 393).
    // The version rule, pinned over this tree's 393: every card was written
    // again with version 1, then the M7 writer chose other cards for
    // `lh_mod5`, `pad_empty` and `setid_excludes_fields` (three files).
    // E153: 385 files, the same rule's hash with the seven `E153` files and
    // the one that is gone left out too, measured over 9ff2e101's files and
    // equal to this tree's.
    // 390 files, the same rule's hash with the three `COST` files left out too,
    // the same over the files before those lines changed and over master's.
    // Both together: 382 files, the same rule's hash with the three `COST`,
    // the seven `E153` files and the one that is gone left out, measured over
    // ca62deb2's files, ba9e527f's and this tree's: one value.
    // A keyed md1 card holds each key with its parent fingerprint (md1
    // field 0x06): the files with a keyed card, and those with the xpub of
    // one, were written again, so the value moved. The same 382 files.
    const BASE: &str = "d0b4e5809bcfc914307ecbead1b5087b6896a02f22bb1cbf64b9b292cade1d38";
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| {
            !EXCEPT.contains(&n.as_str())
                && !STAGE2.contains(&n.as_str())
                && !E88.contains(&n.as_str())
                && !E90.contains(&n.as_str())
                && !E98.contains(&n.as_str())
                && !E104.contains(&n.as_str())
                && !E105.contains(&n.as_str())
                && !PP_RV.contains(&n.as_str())
                && !E153.contains(&n.as_str())
                && !COST.contains(&n.as_str())
        })
        .collect();
    names.sort();
    assert_eq!(names.len(), 382);
    let mut h = Sha256::new();
    for n in &names {
        h.update(n.as_bytes());
        h.update(b"\n");
        let mut bytes = std::fs::read(dir.join(n)).unwrap();
        if E164.contains(&n.as_str()) {
            let text = String::from_utf8(bytes).unwrap();
            assert!(text.contains(E164_NOW), "{n}");
            bytes = text.replace(E164_NOW, E164_BEFORE).into_bytes();
        }
        h.update(bytes);
    }
    let got = h.finalize().iter().fold(String::new(), |mut t, b| {
        let _ = write!(t, "{b:02x}");
        t
    });
    assert_eq!(got, BASE);
    // E105_BASE (review M7): each E105 file as JSON, its `repair` and `note`
    // removed, written compact with its keys sorted (serde_json's map), hashed
    // as `name + "\n" + text` in E105's order. Measured over 5f60b0a61's
    // files (before E105) and equal to this tree's.
    // A keyed md1 card holds each key with its parent fingerprint (md1 field
    // 0x06): the chunk files of a keyed card were written again, so the value
    // moved. Their headers did not.
    const E105_BASE: &str = "5063e9d8006801858b140f054c916ec2b7e6559b4c35cf15adc202ce328c3949";
    let mut h = Sha256::new();
    for n in &E105 {
        let text = std::fs::read_to_string(dir.join(n))
            .unwrap_or_else(|e| panic!("{n} is missing or unreadable: {e}"));
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let o = v.as_object_mut().unwrap();
        o.remove("repair");
        o.remove("note");
        h.update(n.as_bytes());
        h.update(b"\n");
        h.update(serde_json::to_string(&v).unwrap().as_bytes());
    }
    let got = h.finalize().iter().fold(String::new(), |mut t, b| {
        let _ = write!(t, "{b:02x}");
        t
    });
    assert_eq!(
        got, E105_BASE,
        "an E105 vector's card strings or headers moved"
    );
    for n in &EXCEPT[..4] {
        assert!(dir.join(n).is_file(), "{n} is missing");
    }
    assert!(
        !dir.join(EXCEPT[4]).exists(),
        "the floor-flag vector is back"
    );
    // The guard: a file left out holds no card string (`mr1` and 20 or more
    // bech32 data characters, any case) and no header bits.
    const BECH32: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    for n in STAGE2
        .iter()
        .chain(&E88)
        .chain(&E90)
        .chain(&E153)
        .chain(&COST)
    {
        let text = std::fs::read_to_string(dir.join(n))
            .unwrap_or_else(|e| panic!("{n} is missing or unreadable: {e}"))
            .to_lowercase();
        let bytes = text.as_bytes();
        let holds_card = bytes.windows(3).enumerate().any(|(i, w)| {
            w == b"mr1"
                && bytes[i + 3..]
                    .iter()
                    .take_while(|b| BECH32.contains(b))
                    .count()
                    >= 20
        });
        assert!(!holds_card, "{n} holds a card string");
        assert!(!text.contains("\"header_bits\""), "{n} holds header bits");
    }
}
