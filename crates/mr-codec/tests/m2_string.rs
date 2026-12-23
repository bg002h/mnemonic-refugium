//! M2 rows: the string layer and the `repair` core (spec §3 "String layer
//! and checksum", normative, frozen).
//!
//! One test per TRACE row, named exactly as the row: `m2_str_hrp_mr`,
//! `m2_str_mixed_case_refused`, `m2_str_regular_code_only`,
//! `m2_str_polymod_init`, `m2_str_residue_drift`,
//! `m2_str_checksum_create_verify`, `m2_repair_t4`,
//! `m2_repair_prechecks_refused`, `m2_repair_positions_output`,
//! `m2_str_vec_valid16`, `m2_str_vec_md_residue_mr`,
//! `m2_str_vec_md_residue_md`, `m2_repair_vec_pos2`,
//! `m2_str_vec_mixed_case_81_symbols`, `m2_str_md_rejects_mr`.
//!
//! External facts are pinned against their source text, not the spec draft:
//! BIP 93's `ms32_polymod` (generator and init `0x23181b3`) is re-implemented
//! below from the BIP's Python, and BIP 173's `bech32_hrp_expand` likewise.

use mr_codec::Error;
use mr_codec::bch::{
    self, CHECKSUM_SYMBOLS, CODEWORD_SYMBOLS_MAX, DATA_SYMBOLS_MAX, HRP, MR_REGULAR_CONST,
    RESIDUE_DOMAIN,
};
use mr_codec::codex32::{self, ALPHABET, PREFIX};
use mr_codec::corpus;
use mr_codec::repair::{self, Correction, EXIT_FAILED};

// The spec's four layout-independent vectors (§3, L1869-L1878 at a3897e5).
/// Their 16 data symbols: the version, then zeros.
const V1_16: [u8; 16] = [
    mr_codec::layout::VERSION,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
];
/// One data symbol over the cap, the same way.
fn v1_81() -> Vec<u8> {
    let mut data = vec![0u8; 81];
    data[0] = mr_codec::layout::VERSION;
    data
}
const VALID16: &str = "mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth";
const MD_RESIDUE_MR: &str = "mr1pqqqqqqqqqqqqqqqkgy93kk4mxq7f";
const MD_RESIDUE_MD: &str = "mr1pqqqqqqqqqqqqqqq857zc65e2wfrt";
const POS2: &str = "mr1pqpqqqqqqqqqqqqqkp84zc4lkrsth";

/// BIP 93's `ms32_polymod`, transcribed from the BIP's Python (bip-0093,
/// "Checksum"): generator, init `0x23181b3`, shift 60, mask
/// `0x0fffffffffffffff`.
fn bip93_ms32_polymod(values: &[u8]) -> u128 {
    const GEN: [u128; 5] = [
        0x19dc500ce73fde210,
        0x1bfae00def77fe529,
        0x1fbd920fffe7bee52,
        0x1739640bdeee3fdad,
        0x07729a039cfc75f5a,
    ];
    let mut residue: u128 = 0x23181b3;
    for &v in values {
        let b = residue >> 60;
        residue = ((residue & 0x0fffffffffffffff) << 5) ^ u128::from(v);
        for (i, g) in GEN.iter().enumerate() {
            if (b >> i) & 1 == 1 {
                residue ^= g;
            }
        }
    }
    residue
}

/// BIP 173's `bech32_hrp_expand`, transcribed from the BIP's Python.
fn bip173_hrp_expand(s: &str) -> Vec<u8> {
    let mut v: Vec<u8> = s.bytes().map(|c| c >> 5).collect();
    v.push(0);
    v.extend(s.bytes().map(|c| c & 31));
    v
}

/// A string over `data` whose checksum is computed with an arbitrary `hrp`
/// and target `constant` straight from the BIP 93 polymod, bypassing every
/// cap of the encoder (to forge over-length words and foreign residues).
fn forge(hrp: &str, constant: u128, data: &[u8]) -> String {
    let mut input = bip173_hrp_expand(hrp);
    input.extend_from_slice(data);
    input.extend([0u8; 13]);
    let p = bip93_ms32_polymod(&input) ^ constant;
    let mut s = String::from("mr1");
    for &d in data {
        s.push(ALPHABET.as_bytes()[d as usize] as char);
    }
    for i in 0..13 {
        s.push(ALPHABET.as_bytes()[((p >> (5 * (12 - i))) & 31) as usize] as char);
    }
    s
}

/// XOR `mask` into the symbol at data-part position `pos` (after `mr1`).
fn corrupt(s: &str, pos: usize, mask: u8) -> String {
    let mut c: Vec<char> = s.chars().collect();
    let i = 3 + pos;
    let sym = ALPHABET
        .find(c[i].to_ascii_lowercase())
        .expect("alphabet char") as u8;
    let new = ALPHABET.as_bytes()[((sym ^ mask) & 31) as usize] as char;
    c[i] = if c[i].is_ascii_uppercase() {
        new.to_ascii_uppercase()
    } else {
        new
    };
    c.into_iter().collect()
}

fn in_string(e: Error) -> (usize, Error) {
    match e {
        Error::InString { index, error } => (index, *error),
        other => panic!("expected a per-string refusal, got {other:?}"),
    }
}

/// The corpus vector named `name` (its manifest entry and its JSON), which
/// must trace to `row`.
fn corpus_vector(name: &str, row: &str) -> serde_json::Value {
    let (manifest, files) = corpus::generate().expect("corpus generates");
    let entry = manifest
        .vectors
        .iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("corpus has no vector {name}"));
    assert!(
        entry.trace_rows.iter().any(|r| r == row),
        "{name} traces to {row}"
    );
    assert!(
        entry.provisional.is_empty(),
        "string-layer vectors are layout-independent (spec §3): {name}"
    );
    let card = files
        .iter()
        .find(|f| f.name == format!("{name}.card.txt"))
        .unwrap_or_else(|| panic!("{name}.card.txt"));
    let json = files
        .iter()
        .find(|f| f.name == format!("{name}.json"))
        .unwrap_or_else(|| panic!("{name}.json"));
    let v: serde_json::Value = serde_json::from_str(&json.contents).unwrap();
    assert_eq!(format!("{}\n", v["input"].as_str().unwrap()), card.contents);
    v
}

#[test]
fn m2_str_hrp_mr() {
    // Spec §3: "**Prefix `mr`** (strings `mr1…`)".
    assert_eq!(HRP, "mr");
    assert_eq!(PREFIX, "mr1");
    let s = codex32::wrap(&[1, 2, 3]).unwrap();
    assert!(s.starts_with("mr1"), "{s}");
    assert_eq!(codex32::unwrap(&s).unwrap(), vec![1, 2, 3]);
    // The upper-case (QR) form reads too.
    assert_eq!(codex32::unwrap(&s.to_uppercase()).unwrap(), vec![1, 2, 3]);
    // Another prefix, or none, is refused; so is the right prefix without the
    // separator.
    for bad in [
        s.replacen("mr1", "md1", 1),
        s.replacen("mr1", "mk1", 1),
        s.replacen("mr1", "ms1", 1),
        s[3..].to_string(),
        format!("mr{}", &s[3..]),
        String::new(),
    ] {
        assert_eq!(codex32::unwrap(&bad), Err(Error::WrongPrefix), "{bad:?}");
    }
}

#[test]
fn m2_str_mixed_case_refused() {
    // Spec §3: "all lower or all upper case (mixed case refused)".
    let s = codex32::wrap(&[0, 7, 31, 12]).unwrap();
    let upper = s.to_uppercase();
    assert!(codex32::unwrap(&s).is_ok());
    assert!(codex32::unwrap(&upper).is_ok());
    // One upper-case data character; an upper-case prefix over lower data; a
    // lower-case prefix over upper data.
    let mut one: Vec<char> = s.chars().collect();
    let k = one
        .iter()
        .skip(3)
        .position(|c| c.is_ascii_lowercase())
        .unwrap()
        + 3;
    one[k] = one[k].to_ascii_uppercase();
    let one: String = one.into_iter().collect();
    for bad in [
        one,
        format!("MR1{}", &s[3..]),
        format!("Mr1{}", &s[3..]),
        format!("mr1{}", &upper[3..]),
    ] {
        assert_eq!(codex32::unwrap(&bad), Err(Error::MixedCase), "{bad}");
        assert_eq!(codex32::parse(&bad), Err(Error::MixedCase), "{bad}");
    }
    // Every character of the alphabet is in the BIP 173 data alphabet, and a
    // character outside it is refused.
    assert_eq!(ALPHABET, "qpzry9x8gf2tvdw0s3jn54khce6mua7l");
    for c in ['1', 'b', 'i', 'o', '!', 'é'] {
        let bad = format!("mr1q{c}{}", &s[4..]);
        assert_eq!(
            codex32::unwrap(&bad),
            Err(Error::InvalidCharacter(c)),
            "{bad}"
        );
    }
}

#[test]
fn m2_str_regular_code_only() {
    // Spec §3: "the **regular** codex32 code only, BCH(93,80,8): at most 80
    // data symbols, then a 13-symbol checksum; no long code".
    assert_eq!(
        (DATA_SYMBOLS_MAX, CHECKSUM_SYMBOLS, CODEWORD_SYMBOLS_MAX),
        (80, 13, 93)
    );
    // Every length 0..=80 wraps and unwraps.
    for n in 0..=80usize {
        let data: Vec<u8> = (0..n).map(|i| (i * 11 % 32) as u8).collect();
        let s = codex32::wrap(&data).unwrap();
        assert_eq!(s.len(), 3 + n + 13);
        assert_eq!(codex32::unwrap(&s).unwrap(), data, "length {n}");
    }
    // 81 data symbols do not fit one string.
    assert_eq!(codex32::wrap(&[0; 81]), Err(Error::TooManyDataSymbols(81)));
    // A non-5-bit value is refused.
    assert_eq!(codex32::wrap(&[3, 32]), Err(Error::SymbolOutOfRange(32)));
    // BIP-93 divergence pin (bch.rs module doc): mr counts the 93 symbols
    // after `mr1`, not BIP 93's expanded length, so 89-93 symbols after the
    // prefix (76-80 data symbols), which current BIP 93 would send to the long
    // code, are valid regular `mr1` strings.
    for n in 76..=80usize {
        let s = codex32::wrap(&vec![7u8; n]).unwrap();
        assert_eq!(s.len() - 3, n + 13);
        assert_eq!(codex32::unwrap(&s).unwrap(), vec![7u8; n], "{n}");
    }
    // A data part over 93 symbols is refused before the checksum, even when
    // the checksum (forged with mr's residue) verifies: 94, 96, 100 and 127
    // symbols. mr has no long code; BIP 93's starts at an expanded length of
    // 96, which is 91 symbols after a two-character HRP's prefix.
    for data_len in [81usize, 83, 87, 114] {
        let s = forge("mr", MR_REGULAR_CONST, &vec![5u8; data_len]);
        let symbols = data_len + 13;
        assert_eq!(
            codex32::unwrap(&s),
            Err(Error::TooManySymbols(symbols)),
            "{symbols} symbols"
        );
        assert_eq!(codex32::parse(&s), Err(Error::TooManySymbols(symbols)));
    }
    // Under 13 symbols there is no checksum to verify.
    for n in 0..13usize {
        let s = format!("mr1{}", "q".repeat(n));
        assert_eq!(codex32::unwrap(&s), Err(Error::TooFewSymbols(n)), "{n}");
    }
    // Exactly 13 symbols is an empty data part with its checksum.
    let empty = codex32::wrap(&[]).unwrap();
    assert_eq!(empty.len(), 16);
    assert_eq!(codex32::unwrap(&empty).unwrap(), Vec::<u8>::new());
    // Display separators are stripped before any check (plan D10), so a
    // grouped 93-symbol string passes and a grouped 94-symbol one does not.
    let full = codex32::wrap(&[9u8; 80]).unwrap();
    let grouped: String = full
        .chars()
        .enumerate()
        .flat_map(|(i, c)| {
            let sep = match i % 7 {
                3 => Some('-'),
                5 => Some(' '),
                6 => Some('\n'),
                _ => None,
            };
            std::iter::once(c).chain(sep)
        })
        .collect();
    assert_eq!(codex32::unwrap(&grouped).unwrap(), vec![9u8; 80]);
    assert_eq!(codex32::strip_separators(&grouped), full);
    assert_eq!(codex32::strip_separators("m r-1\tq\r\nq"), "mr1qq");
    // D10 (*default*): whitespace and `-` are stripped everywhere, before and
    // inside the prefix too, on both the verify and the repair path.
    for s in [
        format!("m r-1{}", &full[3..]),
        format!("-MR1{}", &full[3..].to_uppercase()),
        format!("  m-r 1{}-\n", &full[3..]),
    ] {
        assert_eq!(codex32::unwrap(&s).unwrap(), vec![9u8; 80], "{s:?}");
        assert!(!repair::repair(&[s.as_str()]).unwrap().corrected());
    }
    // `,` is not a separator: it is refused as a character, after the prefix
    // or inside it (where the prefix no longer matches), and `repair` refuses
    // it too rather than stripping it.
    let comma = format!("mr1{},{}", &full[3..10], &full[10..]);
    assert_eq!(codex32::unwrap(&comma), Err(Error::InvalidCharacter(',')));
    assert_eq!(
        repair::repair(&[comma.as_str()]).map_err(in_string),
        Err((0, Error::InvalidCharacter(',')))
    );
    assert_eq!(
        codex32::unwrap(&format!("{full},")),
        Err(Error::InvalidCharacter(','))
    );
    assert_eq!(
        codex32::unwrap(&format!("mr,1{}", &full[3..])),
        Err(Error::WrongPrefix)
    );
}

#[test]
fn m2_str_polymod_init() {
    // md-codec's generator is BIP 93's, term for term.
    assert_eq!(
        md_codec::bch::GEN_REGULAR,
        [
            0x19dc500ce73fde210,
            0x1bfae00def77fe529,
            0x1fbd920fffe7bee52,
            0x1739640bdeee3fdad,
            0x07729a039cfc75f5a,
        ]
    );
    // Its init is 0x23181b3: the polymod of nothing is the init.
    assert_eq!(md_codec::bch::polymod_run(&[]), 0x23181b3);
    assert_eq!(bip93_ms32_polymod(&[]), 0x23181b3);
    // hrp_expand is BIP 173's: m = 109, r = 114.
    assert_eq!(md_codec::bch::hrp_expand("mr"), vec![3, 3, 0, 13, 18]);
    assert_eq!(bip173_hrp_expand("mr"), vec![3, 3, 0, 13, 18]);
    // mr's polymod is BIP 93's over hrp_expand("mr") ‖ symbols, on assorted
    // inputs.
    let mut x: u64 = 0x0123_4567_89ab_cdef;
    for len in [0usize, 1, 13, 29, 80, 93] {
        let syms: Vec<u8> = (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x & 31) as u8
            })
            .collect();
        let mut input = bip173_hrp_expand("mr");
        input.extend_from_slice(&syms);
        assert_eq!(bch::polymod(&syms), bip93_ms32_polymod(&input), "len {len}");
    }
}

#[test]
fn m2_str_residue_drift() {
    // Spec §3: the top 65 bits of SHA-256 of the domain string, independently
    // of the library's own function.
    use bitcoin::hashes::{Hash, sha256};
    let top65 = |d: &str| {
        let h = sha256::Hash::hash(d.as_bytes());
        u128::from_be_bytes(h.as_byte_array()[..16].try_into().unwrap()) >> 63
    };
    assert_eq!(RESIDUE_DOMAIN, "shibbolethnumsrefugium");
    assert_eq!(RESIDUE_DOMAIN.len(), 22, "the 22 ASCII bytes");
    assert_eq!(top65(RESIDUE_DOMAIN), MR_REGULAR_CONST);
    assert_eq!(MR_REGULAR_CONST, 0x085d21404aee15059);
    assert_eq!(bch::residue_from_domain(RESIDUE_DOMAIN), MR_REGULAR_CONST);
    // The same rule reproduces md1's and mk1's residues, as their crates
    // carry them.
    assert_eq!(top65("shibbolethnums"), md_codec::bch::MD_REGULAR_CONST);
    assert_eq!(md_codec::bch::MD_REGULAR_CONST, 0x0815c07747a3392e7);
    assert_eq!(
        bch::residue_from_domain("shibbolethnums"),
        md_codec::bch::MD_REGULAR_CONST
    );
    assert_eq!(top65("shibbolethnumskey"), mk_codec::MK_REGULAR_CONST);
    assert_eq!(mk_codec::MK_REGULAR_CONST, 0x1062435f91072fa5c);
    assert_eq!(
        bch::residue_from_domain("shibbolethnumskey"),
        mk_codec::MK_REGULAR_CONST
    );
    // Three distinct residues, each a 65-bit value.
    assert_ne!(MR_REGULAR_CONST, md_codec::bch::MD_REGULAR_CONST);
    assert_ne!(MR_REGULAR_CONST, mk_codec::MK_REGULAR_CONST);
    assert_eq!(bch::residue_from_domain(RESIDUE_DOMAIN) >> 65, 0, "65 bits");
}

#[test]
fn m2_str_checksum_create_verify() {
    // Spec §3: "Checksum: the 13 symbols of polymod(hrp_expand("mr") ‖ data ‖
    // [0; 13]) ⊕ MR_REGULAR_CONST, most significant first; a string is valid
    // iff polymod(hrp_expand("mr") ‖ data ‖ checksum) = MR_REGULAR_CONST".
    for n in [0usize, 1, 16, 40, 79, 80] {
        let data: Vec<u8> = (0..n).map(|i| ((i * 7 + 3) % 32) as u8).collect();
        let cs = bch::create_checksum(&data);
        // The construction, from the BIP 93 polymod directly.
        let mut input = bip173_hrp_expand("mr");
        input.extend_from_slice(&data);
        input.extend([0u8; 13]);
        let p = bip93_ms32_polymod(&input) ^ MR_REGULAR_CONST;
        let want: Vec<u8> = (0..13)
            .map(|i| ((p >> (5 * (12 - i))) & 31) as u8)
            .collect();
        assert_eq!(cs.to_vec(), want, "length {n}");
        let mut word = data.clone();
        word.extend_from_slice(&cs);
        assert!(bch::verify(&word));
        assert_eq!(bch::polymod(&word), MR_REGULAR_CONST);
        // Every single substitution breaks it.
        for i in 0..word.len() {
            for m in 1u8..32 {
                let mut w = word.clone();
                w[i] ^= m;
                assert!(!bch::verify(&w), "length {n} pos {i} mask {m}");
            }
        }
        // md1's residue over the same data does not verify as mr1, and md-codec
        // does not accept mr1's codeword under either prefix.
        let md_cs = md_codec::bch::bch_create_checksum_regular("mr", &data);
        let mut md_word = data.clone();
        md_word.extend_from_slice(&md_cs);
        assert!(!bch::verify(&md_word));
        assert!(!md_codec::bch::bch_verify_regular("mr", &word));
        assert!(!md_codec::bch::bch_verify_regular("md", &word));
    }
    // Under 13 symbols nothing verifies.
    for n in 0..13 {
        assert!(!bch::verify(&vec![0u8; n]));
    }
}

#[test]
fn m2_repair_t4() {
    // Spec §3: "corrects up to **4 substitutions per string** (the code's t =
    // 4)".
    assert_eq!(repair::MAX_CORRECTIONS, 4);
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    for data_len in [0usize, 16, 40, 80] {
        let data: Vec<u8> = (0..data_len).map(|i| ((i * 5 + 1) % 32) as u8).collect();
        let good = codex32::wrap(&data).unwrap();
        let l = data_len + 13;
        for errors in 1..=4usize {
            for _ in 0..40 {
                let mut pos = std::collections::BTreeSet::new();
                while pos.len() < errors {
                    pos.insert(next(l));
                }
                let mut bad = good.clone();
                for &p in &pos {
                    bad = corrupt(&bad, p, (next(31) + 1) as u8);
                }
                let r = repair::repair(&[bad.as_str()]).expect("t <= 4 corrects");
                assert_eq!(r.strings, vec![good.clone()]);
                // E105: corrected (16), no oracle (4); the checksum layer's
                // strings are no card, so `mr repair` adds 2 (22).
                assert_eq!(r.exit_code_with(true), 20);
                assert_eq!(r.exit_code(mr_codec::Network::Main), 22);
                let got: Vec<usize> = r.corrections.iter().map(|c| c.position).collect();
                assert_eq!(got, pos.iter().copied().collect::<Vec<_>>());
            }
        }
        // Five or more substitutions never come back as the original string.
        for errors in 5..=8usize {
            for _ in 0..40 {
                let mut pos = std::collections::BTreeSet::new();
                while pos.len() < errors {
                    pos.insert(next(l));
                }
                let mut bad = good.clone();
                for &p in &pos {
                    bad = corrupt(&bad, p, (next(31) + 1) as u8);
                }
                if let Ok(r) = repair::repair(&[bad.as_str()]) {
                    assert_ne!(r.strings, vec![good.clone()], "{errors} errors");
                    // Whatever it returns is a valid codeword and says what it
                    // changed.
                    assert!(codex32::unwrap(&r.strings[0]).is_ok());
                    assert!(r.corrections.len() <= 4);
                }
            }
        }
    }
    // A pinned five-substitution pattern on VALID16 is refused.
    let mut five = VALID16.to_string();
    for p in [1usize, 4, 7, 10, 13] {
        five = corrupt(&five, p, 0x1F);
    }
    assert_eq!(
        repair::repair(&[five.as_str()]).map_err(in_string),
        Err((0, Error::Uncorrectable))
    );
}

#[test]
fn m2_repair_prechecks_refused() {
    // Spec §3: `repair` "refuses a mixed-case string and a string whose **data
    // part** (the symbols after `mr1`) is over 93 symbols, 80 data plus 13
    // checksum, before correcting".
    let one_error = corrupt(VALID16, 5, 3);
    assert!(repair::repair(&[one_error.as_str()]).is_ok());
    // Mixed case, with and without a symbol error.
    for bad in [
        format!("MR1{}", &one_error[3..]),
        format!("MR1{}", &VALID16[3..]),
        format!("mr1{}", VALID16[3..].to_uppercase()).replacen('Q', "q", 1),
    ] {
        assert_eq!(
            repair::repair(&[bad.as_str()]).map_err(in_string),
            Err((0, Error::MixedCase)),
            "{bad}"
        );
    }
    // Over 93 symbols after mr1: refused whether the word is clean or carries
    // one error (β has order 93, so correcting it could alias).
    let long = forge("mr", MR_REGULAR_CONST, &[0u8; 90]);
    let long_bad = corrupt(&long, 7, 0x1F);
    for bad in [&long, &long_bad] {
        assert_eq!(
            repair::repair(&[bad.as_str()]).map_err(in_string),
            Err((0, Error::TooManySymbols(103)))
        );
    }
    // 81 data symbols (94 after mr1) with its own valid checksum.
    let s81 = forge("mr", MR_REGULAR_CONST, &[0u8; 81]);
    assert_eq!(
        repair::repair(&[s81.as_str()]).map_err(in_string),
        Err((0, Error::TooManySymbols(94)))
    );
    // Other malformations are refused too, never "corrected".
    assert_eq!(
        repair::repair(&[VALID16.replacen("mr1", "md1", 1)]).map_err(in_string),
        Err((0, Error::WrongPrefix))
    );
    assert_eq!(
        repair::repair(&["mr1qqqbqqqqqqqqqqqqq5saqe93dj7z0t"]).map_err(in_string),
        Err((0, Error::InvalidCharacter('b')))
    );
    // A refused character is reported as typed, in its own case.
    assert_eq!(
        repair::repair(&["MR1QQQBQQQQQQQQQQQQQ5SAQE93DJ7Z0T"]).map_err(in_string),
        Err((0, Error::InvalidCharacter('B')))
    );
    assert_eq!(
        repair::repair(&["mr1qqqqq"]).map_err(in_string),
        Err((0, Error::TooFewSymbols(5)))
    );
    // No strings at all.
    assert_eq!(repair::repair::<&str>(&[]), Err(Error::NoStrings));
    // Atomic: the refusal names the failing string, and a good string beside
    // it yields nothing.
    let upper_mixed = format!("MR1{}", &VALID16[3..]);
    let r = repair::repair(&[one_error.as_str(), VALID16, upper_mixed.as_str()]);
    assert_eq!(r.map_err(in_string), Err((2, Error::MixedCase)));
    // The refusal's text names the string.
    let e = repair::repair(&[VALID16, s81.as_str()]).unwrap_err();
    assert_eq!(
        e.to_string(),
        "string 1: the string has 94 symbols after mr1; the regular code allows at most 93 \
         (80 data plus 13 checksum)"
    );
}

#[test]
fn m2_repair_positions_output() {
    // Spec §3: "prints **every** corrected position with its old and new
    // character, numbering positions **0-indexed from the first symbol after
    // `mr1`**".
    let a = codex32::wrap(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]).unwrap();
    let b = codex32::wrap(&[31; 20]).unwrap();
    let c = codex32::wrap(&[0; 40]).unwrap();
    // a: two errors, one in the checksum (position 20). b: clean, upper case
    // and grouped. c: four errors, the first at position 0, the last the last
    // checksum symbol, and grouped (separators do not count as positions).
    let a_bad = corrupt(&corrupt(&a, 3, 1), 20, 0x10);
    let b_in: String = b
        .to_uppercase()
        .chars()
        .enumerate()
        .flat_map(|(i, ch)| std::iter::once(ch).chain((i % 4 == 3).then_some('-')))
        .collect();
    let c_bad = [0usize, 9, 30, 52]
        .iter()
        .fold(c.clone(), |s, &p| corrupt(&s, p, 0x05));
    let c_in = format!("{} {}", &c_bad[..10], &c_bad[10..]);
    let r = repair::repair(&[a_bad.as_str(), b_in.as_str(), c_in.as_str()]).unwrap();
    assert_eq!(r.strings, vec![a.clone(), b.to_uppercase(), c.clone()]);
    let ch = |s: &str, p: usize| s[3..].chars().nth(p).unwrap().to_ascii_lowercase();
    let want: Vec<Correction> = [(0usize, 3usize), (0, 20), (2, 0), (2, 9), (2, 30), (2, 52)]
        .iter()
        .map(|&(i, p)| {
            let (bad, good) = if i == 0 { (&a_bad, &a) } else { (&c_bad, &c) };
            Correction {
                string_index: i,
                position: p,
                was: ch(bad, p),
                now: ch(good, p),
            }
        })
        .collect();
    assert_eq!(r.corrections, want);
    assert_eq!(r.exit_code_with(true), 20);
    assert_eq!(r.exit_code(mr_codec::Network::Main), 22);
    let pos = |c: &Correction| format!("position {}: '{}' -> '{}'", c.position, c.was, c.now);
    let expected = format!(
        "# Repair report\n\
         #   mr1 string 0: 2 corrections at {}, {}\n\
         #   mr1 string 2: 4 corrections at {}, {}, {}, {}\n\
         {}\n{}\n{}\n",
        pos(&want[0]),
        pos(&want[1]),
        pos(&want[2]),
        pos(&want[3]),
        pos(&want[4]),
        pos(&want[5]),
        a,
        b.to_uppercase(),
        c
    );
    assert_eq!(r.render_text(), expected);
    // Nothing corrected: no report lines, exit 0.
    let clean = repair::repair(&[a.as_str(), b.as_str()]).unwrap();
    assert!(!clean.corrected());
    assert_eq!(clean.exit_code_with(true), 0);
    assert_eq!(clean.exit_code(mr_codec::Network::Main), 2);
    assert_eq!(clean.render_text(), format!("{a}\n{b}\n"));
    // A failure maps to 2 (the CLI's exit for any `Err`).
    assert_eq!(EXIT_FAILED, 2);
}

#[test]
fn m2_str_vec_valid16() {
    // Spec §3: "**`mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth`**, **checksum-valid**".
    assert_eq!(codex32::wrap(&V1_16).unwrap(), VALID16);
    assert_eq!(codex32::unwrap(VALID16).unwrap(), V1_16.to_vec());
    assert_eq!(
        codex32::unwrap(&VALID16.to_uppercase()).unwrap(),
        V1_16.to_vec()
    );
    let r = repair::repair(&[VALID16]).unwrap();
    assert_eq!(r.strings, vec![VALID16.to_string()]);
    // E105: nothing corrected; the string is no card (2).
    assert_eq!(r.exit_code_with(true), 0);
    assert_eq!(r.exit_code(mr_codec::Network::Main), 2);
    let v = corpus_vector("m2_str_vec_valid16", "m2_str_vec_valid16");
    assert_eq!(v["input"], VALID16);
    assert_eq!(v["verify"]["ok"], true);
    assert_eq!(v["verify"]["data_symbols"], 16);
    assert_eq!(v["repair"]["exit"], 2);
}

#[test]
fn m2_str_vec_md_residue_mr() {
    // Spec §3: "`mr1pqqqqqqqqqqqqqqqkgy93kk4mxq7f`, md1's residue
    // `MD_REGULAR_CONST` over `hrp_expand("mr")`, refused".
    assert_eq!(
        forge("mr", md_codec::bch::MD_REGULAR_CONST, &V1_16),
        MD_RESIDUE_MR
    );
    assert_eq!(codex32::unwrap(MD_RESIDUE_MR), Err(Error::ChecksumInvalid));
    // md-codec's own verify accepts it over "mr": exactly the reuse the new
    // residue exists to defeat.
    let syms = codex32::parse(MD_RESIDUE_MR).unwrap().symbols;
    assert!(md_codec::bch::bch_verify_regular("mr", &syms));
    // Nor can `repair` turn it into an mr1 word: the two residues differ by
    // more than 4 substitutions here.
    assert_eq!(
        repair::repair(&[MD_RESIDUE_MR]).map_err(in_string),
        Err((0, Error::Uncorrectable))
    );
    let v = corpus_vector("m2_str_vec_md_residue_mr", "m2_str_vec_md_residue_mr");
    assert_eq!(v["verify"]["ok"], false);
    assert_eq!(
        v["verify"]["refusal"],
        Error::ChecksumInvalid.to_string().as_str()
    );
}

#[test]
fn m2_str_vec_md_residue_md() {
    // Spec §3: "`mr1pqqqqqqqqqqqqqqq857zc65e2wfrt`, md1's residue over
    // `hrp_expand("md")` (the md1 string `md1pqqqqqqqqqqqqqqq857zc65e2wfrt`
    // with its HRP changed), refused".
    assert_eq!(
        forge("md", md_codec::bch::MD_REGULAR_CONST, &V1_16),
        MD_RESIDUE_MD
    );
    let md1 = MD_RESIDUE_MD.replacen("mr1", "md1", 1);
    assert_eq!(md1, "md1pqqqqqqqqqqqqqqq857zc65e2wfrt");
    let syms = codex32::parse(MD_RESIDUE_MD).unwrap().symbols;
    assert!(
        md_codec::bch::bch_verify_regular("md", &syms),
        "a valid md1 word"
    );
    assert_eq!(codex32::unwrap(MD_RESIDUE_MD), Err(Error::ChecksumInvalid));
    assert_eq!(
        repair::repair(&[MD_RESIDUE_MD]).map_err(in_string),
        Err((0, Error::Uncorrectable))
    );
    let v = corpus_vector("m2_str_vec_md_residue_md", "m2_str_vec_md_residue_md");
    assert_eq!(v["verify"]["ok"], false);
}

#[test]
fn m2_repair_vec_pos2() {
    // Spec §3: "`mr1pqpqqqqqqqqqqqqqkp84zc4lkrsth` (one substitution at data
    // position 2 …), refused by every verb and corrected by `mr repair` to the
    // checksum-valid string, with the expected output naming **position 2**,
    // `p` → `q`, and exit code 5"; errata E105 makes that 5 exit 22 (below).
    assert_eq!(codex32::unwrap(POS2), Err(Error::ChecksumInvalid));
    let r = repair::repair(&[POS2]).unwrap();
    assert_eq!(r.strings, vec![VALID16.to_string()]);
    assert_eq!(
        r.corrections,
        vec![Correction {
            string_index: 0,
            position: 2,
            was: 'p',
            now: 'q'
        }]
    );
    // E105: 16 corrected + 4 no oracle + 2 no card.
    assert_eq!(r.exit_code(mr_codec::Network::Main), 22);
    assert_eq!(
        r.render_text(),
        "# Repair report\n\
         #   mr1 string 0: 1 correction at position 2: 'p' -> 'q'\n\
         mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth\n"
    );
    // Upper case and grouped, the same position; the report's characters
    // keep the input's case, like the corrected string.
    let r = repair::repair(&["MR1PQ-PQQQ QQQQ-QQQQ-QQKP-84ZC-4LKR-STH"]).unwrap();
    assert_eq!(r.strings, vec![VALID16.to_uppercase()]);
    assert_eq!(r.corrections[0].position, 2);
    assert_eq!((r.corrections[0].was, r.corrections[0].now), ('P', 'Q'));
    assert!(r.render_text().contains("position 2: 'P' -> 'Q'"));
    let v = corpus_vector("m2_repair_vec_pos2", "m2_repair_vec_pos2");
    assert_eq!(v["verify"]["ok"], false);
    assert_eq!(v["repair"]["exit"], 22);
    assert_eq!(v["repair"]["strings"][0], VALID16);
    assert_eq!(v["repair"]["corrections"][0]["position"], 2);
    assert_eq!(v["repair"]["corrections"][0]["was"], "p");
    assert_eq!(v["repair"]["corrections"][0]["now"], "q");
    assert_eq!(v["repair"]["report"], r_text_pos2());
}

fn r_text_pos2() -> &'static str {
    "# Repair report\n#   mr1 string 0: 1 correction at position 2: 'p' -> 'q'\n\
     mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth\n"
}

#[test]
fn m2_str_vec_mixed_case_81_symbols() {
    // Spec §3: "a mixed-case string, refused, and an 81-data-symbol string,
    // refused" (the string-layer halves; the valid card is M6's).
    let mixed = format!("mr1{}{}", "PQQQQQQQ", &VALID16[11..]);
    assert_eq!(mixed, "mr1PQQQQQQQqqqqqqqqkp84zc4lkrsth");
    assert_eq!(codex32::unwrap(&mixed), Err(Error::MixedCase));
    assert_eq!(
        repair::repair(&[mixed.as_str()]).map_err(in_string),
        Err((0, Error::MixedCase))
    );
    let s81 = forge("mr", MR_REGULAR_CONST, &v1_81());
    assert_eq!(s81.len(), 3 + 94);
    assert_eq!(codex32::unwrap(&s81), Err(Error::TooManySymbols(94)));
    assert_eq!(codex32::wrap(&[0; 81]), Err(Error::TooManyDataSymbols(81)));
    let v = corpus_vector("m2_str_vec_mixed_case", "m2_str_vec_mixed_case_81_symbols");
    assert_eq!(v["input"], mixed.as_str());
    assert_eq!(
        v["verify"]["refusal"],
        Error::MixedCase.to_string().as_str()
    );
    assert_eq!(v["repair"]["exit"], 2);
    let v = corpus_vector(
        "m2_str_vec_81_data_symbols",
        "m2_str_vec_mixed_case_81_symbols",
    );
    assert_eq!(v["input"], s81.as_str());
    assert_eq!(
        v["verify"]["refusal"],
        Error::TooManySymbols(94).to_string().as_str()
    );
    assert_eq!(v["repair"]["exit"], 2);
}

#[test]
fn m2_str_md_rejects_mr() {
    // Spec §3: "Stock `md` rejects the `mr` prefix".
    for s in [
        VALID16.to_string(),
        VALID16.to_uppercase(),
        POS2.to_string(),
    ] {
        assert!(md_codec::decode::decode_md1_string(&s).is_err(), "{s}");
        assert!(md_codec::codex32::unwrap_string(&s).is_err(), "{s}");
        assert!(md_codec::chunk::reassemble(&[s.as_str()]).is_err(), "{s}");
        assert!(
            md_codec::chunk::correct_chunks(&[s.as_str()]).is_err(),
            "{s}"
        );
    }
    // Nor does md's checksum accept mr's word under md's prefix: renaming the
    // prefix does not make a card md reads.
    let renamed = VALID16.replacen("mr1", "md1", 1);
    assert!(md_codec::codex32::unwrap_string(&renamed).is_err());
    // And mr refuses an md1 string (md1's own valid word).
    let md1 = md_codec::codex32::wrap_payload(&[0u8; 10], 80).unwrap();
    assert!(md_codec::codex32::unwrap_string(&md1).is_ok());
    assert_eq!(codex32::unwrap(&md1), Err(Error::WrongPrefix));
}

#[test]
fn repair_card_consumer_contract_withholds_non_cards() {
    let net = mr_codec::Network::Main;
    let clean = repair::repair_card(&[VALID16]).unwrap();
    assert!(!clean.prints(clean.decodes(net)));
    assert_eq!(clean.exit_code(net), 2);
    let mut damaged = VALID16.to_owned();
    damaged.replace_range(8..9, "p");
    let corrected = repair::repair_card(&[damaged]).unwrap();
    assert!(corrected.prints(corrected.decodes(net)));
    assert_eq!(corrected.exit_code(net), 22);
    assert!(repair::repair_card(&[VALID16, VALID16]).is_err());
}
