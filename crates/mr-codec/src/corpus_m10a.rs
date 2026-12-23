//! M10a's vector family (plan §4): seeds, letters and BIP-85 children
//! (spec §1a, §5c), the hot seat, seating and kits.
//!
//! Every value here comes from the code under test; the M10a tests read the
//! committed files from disk and check them against published reference
//! vectors (Trezor's `vectors.json`, BIP-85's and BIP-93's) and independent
//! oracles, and replay every refusal vector through the library, so a
//! regenerated corpus that drifts from the spec fails there, not here.
//!
//! **Test data only.** The seeds in these vectors are public test data: the
//! Trezor and BIP-85 reference vectors, and synthetic seeds whose entropy is
//! `SHA-256("mr-m10a-test-seed/" ‖ letter ‖ tag)` with the top nibble set to
//! the letter. The seating and letters vectors derive keys at the path
//! convention's paths, at the purpose number 270028; no vector is tagged
//! since §9 Q35's closing (spec PR 35, [`provisional`]).

use std::collections::{BTreeMap, BTreeSet};

use bitcoin::hashes::{Hash, sha256};
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::Error;
use crate::seeds::{self, PassphraseKey, SeedLanguage, SeedMode, SeedOptions, read_seeds};

/// One M10a vector: its name, its TRACE rows and its JSON body.
#[derive(Debug, Clone)]
pub struct M10aVector {
    /// The file stem.
    pub name: &'static str,
    /// The TRACE rows it serves.
    pub trace_rows: Vec<&'static str>,
    /// The JSON body (with `name` and `trace_rows`).
    pub body: Value,
}

/// Trezor `vectors.json` `japanese[23]`'s entropy (also `spanish[23]`'s and
/// `english[23]`'s).
pub const TREZOR_ENTROPY: &str = "f585c11aec520db57dd353c69554b21a89b20fb0650966fa0a9d6f74fd989d8f";
/// Trezor's passphrase.
pub const TREZOR: &str = "TREZOR";
/// Trezor `spanish[23]`.
pub const ES_WORDS: &str = "vampiro célula dos simio bono sondeo vencer haz remar papel castor codo nivel alarma rapaz ofensa gripe sagaz otro tabaco esfuerzo rojizo jinete traje";
/// [`ES_WORDS`] typed without accents and cut to 4 letters (spec §5c).
pub const ES_TYPED: &str = "vamp celu dos simi bono sond venc haz rema pape cast codo nive alar rapa ofen grip saga otro taba esfu roji jine traj";
/// Trezor `english[23]`.
pub const EN_WORDS: &str = "void come effort suffer camp survey warrior heavy shoot primary clutch crush open amazing screen patrol group space point ten exist slush involve unfold";
/// Trezor `english[0]`.
pub const EN12_WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// BIP-93 test vector 4 (a 32-byte master seed).
pub const BIP93_VEC4: &str =
    "ms10leetsllhdmn9m42vcsamx24zrxgs3qrl7ahwvhw4fnzrhve25gvezzyqqtum9pgv99ycma";
/// Twelve words valid in English and in French (typed without accents) that
/// give two different sentences.
pub const EN_FR_AMBIGUOUS: &str =
    "veteran crucial exact danger mobile junior sphere talent humble fatal spatial sentence";

/// Twelve words valid in English and French with one sentence whose
/// readings give letters K and L (the M10a fold, AB M-2).
pub const EN_FR_ONE_SENTENCE_TWO_LETTERS: &str =
    "phrase minute stable question rival cycle dragon mobile palace nature voyage simple";
/// Its English and French entropies.
const EN_FR_TWO_LETTERS_ENTROPY: [&str; 2] = [
    "a3d1ab4f57cbaa6d9084739f326fd864",
    "b8939b88e2cd0e7b52b4ebb0745bfbee",
];

/// A synthetic test seed's entropy: `SHA-256("mr-m10a-test-seed/" ‖ letter
/// ‖ tag)`, the first `bytes` bytes, the top nibble set to `letter`.
pub fn test_entropy(letter: u8, tag: &str, bytes: usize) -> Vec<u8> {
    let mut data = b"mr-m10a-test-seed/".to_vec();
    data.push(letter);
    data.extend(tag.as_bytes());
    let mut e = sha256::Hash::hash(&data).to_byte_array()[..bytes].to_vec();
    e[0] = (letter << 4) | (e[0] & 0x0f);
    e
}

/// The English words of a synthetic 24-word test seed.
pub fn test_words(letter: u8, tag: &str) -> String {
    seeds::Seed::from_entropy(SeedLanguage::English, &test_entropy(letter, tag, 32), "")
        .map(|s| s.words_text().to_string())
        .unwrap_or_default()
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0))
        .collect()
}

fn to_hex(b: &[u8]) -> String {
    use std::fmt::Write;
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

fn plate00(e: &[u8]) -> Result<String, Error> {
    ms_codec::encode(ms_codec::Tag::ENTR, &ms_codec::Payload::Entr(e.to_vec()))
        .map_err(|e| Error::Manifest(e.to_string()))
}

fn plate02(language: u8, e: &[u8]) -> Result<String, Error> {
    ms_codec::encode(
        ms_codec::Tag::ENTR,
        &ms_codec::Payload::Mnem {
            language,
            entropy: e.to_vec(),
        },
    )
    .map_err(|e| Error::Manifest(e.to_string()))
}

/// A `--seeds` run of a seeds vector.
#[derive(Debug, Clone, Default)]
pub struct SeedsCase {
    /// Writer (`create`/`upgrade`) or recovery.
    pub writer: bool,
    /// The inputs.
    pub inputs: Vec<String>,
    /// `--seed-language`.
    pub seed_language: Vec<(usize, SeedLanguage)>,
    /// `--accept-seed-language`.
    pub accept_seed_language: Vec<usize>,
    /// `--accept-12-word`.
    pub accept_12_word: Vec<usize>,
    /// `--passphrase` (`"1"` a position, `"A"` a letter), test passphrases.
    pub passphrases: Vec<(String, String)>,
}

impl SeedsCase {
    /// The case's options.
    pub fn options(&self) -> SeedOptions {
        SeedOptions {
            mode: if self.writer {
                SeedMode::Writer
            } else {
                SeedMode::Recovery
            },
            seed_language: self
                .seed_language
                .iter()
                .copied()
                .collect::<BTreeMap<_, _>>(),
            accept_seed_language: self
                .accept_seed_language
                .iter()
                .copied()
                .collect::<BTreeSet<_>>(),
            accept_12_word: self.accept_12_word.iter().copied().collect(),
            passphrases: self
                .passphrases
                .iter()
                .map(|(k, p)| {
                    let key = match k.parse::<usize>() {
                        Ok(n) => PassphraseKey::Position(n),
                        Err(_) => PassphraseKey::Letter(k.as_bytes()[0] - b'A'),
                    };
                    (key, Zeroizing::new(p.clone()))
                })
                .collect(),
            passphrase_flags: Vec::new(),
            argv_breaks: BTreeSet::new(),
        }
    }

    /// The case as JSON.
    pub fn json(&self) -> Value {
        json!({
            "mode": if self.writer { "writer" } else { "recovery" },
            "inputs": self.inputs,
            "seed_language": self.seed_language.iter()
                .map(|(n, l)| json!([n, l.token()])).collect::<Vec<_>>(),
            "accept_seed_language": self.accept_seed_language,
            "accept_12_word": self.accept_12_word,
            "passphrases": self.passphrases.iter()
                .map(|(k, p)| json!([k, p])).collect::<Vec<_>>(),
        })
    }

    fn refusal(&self) -> Result<String, Error> {
        let inputs: Vec<&str> = self.inputs.iter().map(String::as_str).collect();
        match read_seeds(&inputs, &self.options()) {
            Ok(_) => Err(Error::Manifest(
                "a refusal vector's case was accepted".into(),
            )),
            Err(e) => Ok(e.to_string()),
        }
    }
}

fn refusal(
    name: &'static str,
    row: &'static str,
    kind: &str,
    case: Value,
    text: String,
) -> M10aVector {
    M10aVector {
        name,
        trace_rows: vec![row],
        body: json!({
            "name": name,
            "trace_rows": [row],
            "kind": kind,
            "case": case,
            "refusal": text,
        }),
    }
}

fn seeds_refusal(
    name: &'static str,
    row: &'static str,
    case: SeedsCase,
) -> Result<M10aVector, Error> {
    let text = case.refusal()?;
    Ok(refusal(name, row, "seeds", case.json(), text))
}

/// Stage A: seeds, letters, `--word1`, BIP-85.
fn seeds_vectors() -> Result<Vec<M10aVector>, Error> {
    let mut out = Vec::new();
    let e = hex(TREZOR_ENTROPY);

    // The Japanese and Spanish `0x02` plates (spec §1a L1088).
    {
        let ja = plate02(1, &e)?;
        let es = plate02(3, &e)?;
        let case = SeedsCase {
            inputs: vec![ja.clone(), es.clone()],
            accept_seed_language: vec![1, 2],
            passphrases: vec![("1".into(), TREZOR.into()), ("2".into(), TREZOR.into())],
            ..SeedsCase::default()
        };
        let inputs: Vec<&str> = case.inputs.iter().map(String::as_str).collect();
        let set = read_seeds(&inputs, &case.options())?;
        let side = |s: &seeds::Seed, plate: &str| {
            json!({
                "plate": plate,
                "language": s.language().token(),
                "words": s.words_text().as_str(),
                "seed": to_hex(s.seed_bytes()),
                "master_fingerprint": s.master_fingerprint().to_string(),
                "letter": crate::header::letter_char(s.letter()).to_string(),
            })
        };
        let name = "m10a_seeds_vec_0x02_japanese_spanish";
        out.push(M10aVector {
            name,
            trace_rows: vec![name],
            body: json!({
                "name": name,
                "trace_rows": [name],
                "entropy": TREZOR_ENTROPY,
                "passphrase": TREZOR,
                "japanese": side(&set.seeds[0], &ja),
                "spanish": side(&set.seeds[1], &es),
            }),
        });
    }

    // The block table (spec §5c L2803).
    {
        let name = "m10a_letter_vec_block_table";
        let table: Vec<Value> = (0u8..16)
            .map(|l| {
                let (a, b) = seeds::block_bounds(l);
                json!({
                    "letter": crate::header::letter_char(l).to_string(),
                    "first": a,
                    "last": b,
                })
            })
            .collect();
        let mut examples = serde_json::Map::new();
        for w in ["dog", "hello", "moon", "satoshi", "puppy"] {
            let l = seeds::word1_letter(0, w)?;
            examples.insert(w.into(), json!(crate::header::letter_char(l).to_string()));
        }
        out.push(M10aVector {
            name,
            trace_rows: vec![name],
            body: json!({
                "name": name,
                "trace_rows": [name],
                "table": table,
                "examples": examples,
            }),
        });
    }

    // Accent-less Spanish words cut to 4 letters (spec §5c L2849).
    {
        let name = "m10a_words_vec_spanish_accentless_prefix";
        let plate = plate02(3, &e)?;
        let case = SeedsCase {
            inputs: vec![ES_TYPED.into(), plate.clone()],
            accept_seed_language: vec![1, 2],
            passphrases: vec![("1".into(), TREZOR.into()), ("2".into(), TREZOR.into())],
            ..SeedsCase::default()
        };
        let inputs: Vec<&str> = case.inputs.iter().map(String::as_str).collect();
        let set = read_seeds(&inputs, &case.options())?;
        let s = &set.seeds[0];
        out.push(M10aVector {
            name,
            trace_rows: vec![name],
            body: json!({
                "name": name,
                "trace_rows": [name],
                "typed": ES_TYPED,
                "canonical": s.words_text().as_str(),
                "passphrase": TREZOR,
                "plate": plate,
                "seed": to_hex(s.seed_bytes()),
                "positions": s.positions(),
                "prints": &*set.prints,
            }),
        });
    }

    // Every seeds refusal kind.
    let preimage = ms_codec::encode(
        ms_codec::Tag::HASH,
        &ms_codec::Payload::Preimage(Zeroizing::new([7u8; 32])),
    )
    .map_err(|e| Error::Manifest(e.to_string()))?;
    let mut share_data = vec![0u8];
    share_data.extend(test_entropy(4, "share", 16));
    let share = ms_codec::codex32::Codex32String::from_seed(
        "ms",
        2,
        "entr",
        ms_codec::codex32::Fe::A,
        &share_data,
    )
    .map_err(|e| Error::Manifest(format!("{e:?}")))?
    .to_string();
    let secret_share = ms_codec::codex32::Codex32String::from_seed(
        "ms",
        2,
        "entr",
        ms_codec::codex32::Fe::S,
        &share_data,
    )
    .map_err(|e| Error::Manifest(format!("{e:?}")))?
    .to_string();
    let one = |inputs: Vec<String>| SeedsCase {
        inputs,
        ..SeedsCase::default()
    };
    let seventeen: Vec<String> = (0u8..17)
        .map(|i| test_words(i % 16, &format!("n{i}")))
        .collect();
    let cases: Vec<(&'static str, &'static str, SeedsCase)> = vec![
        (
            "m10a_refuse_ms1_master_seed",
            "m10a_seeds_ms1_bip93_refused",
            one(vec![BIP93_VEC4.into()]),
        ),
        (
            "m10a_refuse_ms1_preimage",
            "m10a_seeds_ms1_preimage_refused",
            one(vec![EN_WORDS.into(), preimage]),
        ),
        (
            "m10a_refuse_ms1_share",
            "m10a_seeds_ms1_share_refused",
            one(vec![share]),
        ),
        (
            "m10a_refuse_ms1_secret_share",
            "m10a_seeds_ms1_secret_share_refused",
            one(vec![secret_share]),
        ),
        (
            "m10a_refuse_words_invalid",
            "m10a_words_invalid_refused",
            one(vec![["abandon"; 12].join(" ")]),
        ),
        (
            "m10a_refuse_words_ambiguous",
            "m10a_words_multi_list_ambiguous_refused",
            one(vec![EN_FR_AMBIGUOUS.into()]),
        ),
        (
            "m10a_refuse_words_not_in_language",
            "m10a_words_language_match",
            SeedsCase {
                inputs: vec![EN_WORDS.into()],
                seed_language: vec![(1, SeedLanguage::French)],
                ..SeedsCase::default()
            },
        ),
        (
            "m10a_refuse_language_consent",
            "m10a_seeds_non_english_needs_consent",
            one(vec![EN_WORDS.into(), plate02(3, &e)?]),
        ),
        (
            "m10a_refuse_seed_language_on_mnem_plate",
            "m10a_seeds_0x00_seed_language",
            SeedsCase {
                inputs: vec![plate02(3, &e)?],
                seed_language: vec![(1, SeedLanguage::French)],
                accept_seed_language: vec![1],
                ..SeedsCase::default()
            },
        ),
        (
            "m10a_refuse_plate_not_english",
            "m10a_seeds_0x00_seed_language",
            SeedsCase {
                writer: true,
                inputs: vec![ES_WORDS.into(), plate00(&e)?],
                accept_seed_language: vec![1],
                ..SeedsCase::default()
            },
        ),
        (
            "m10a_refuse_12_word",
            "m10a_seeds_12word_refused",
            SeedsCase {
                writer: true,
                inputs: vec![EN_WORDS.into(), EN12_WORDS.into()],
                ..SeedsCase::default()
            },
        ),
        (
            "m10a_refuse_seed_count",
            "m10a_seat_gt16_seeds_refused",
            one(seventeen),
        ),
        (
            "m10a_refuse_flag_position",
            "m10a_seat_passphrase_by_position",
            SeedsCase {
                inputs: vec![EN_WORDS.into()],
                passphrases: vec![("2".into(), "x".into())],
                ..SeedsCase::default()
            },
        ),
        (
            "m10a_refuse_passphrase_letter",
            "m10a_seat_passphrase_by_position",
            SeedsCase {
                inputs: vec![test_words(0, "p1"), test_words(0, "p2")],
                passphrases: vec![("A".into(), "x".into())],
                ..SeedsCase::default()
            },
        ),
        (
            "m10a_refuse_ms1_corrupted",
            "m10a_secrets_never_printed",
            one(vec![{
                let mut p = plate00(&test_entropy(6, "secret", 32))?.into_bytes();
                p[20] = if p[20] == b'q' { b'p' } else { b'q' };
                String::from_utf8(p).map_err(|e| Error::Manifest(e.to_string()))?
            }]),
        ),
        (
            "m10a_refuse_words_letter_ambiguous",
            "m10a_words_one_sentence_letters_differ_refused",
            one(vec![EN_FR_ONE_SENTENCE_TWO_LETTERS.into()]),
        ),
        (
            "m10a_refuse_seeds_merge_letters",
            "m10a_seeds_merge_letters_differ_refused",
            SeedsCase {
                inputs: vec![
                    plate02(0, &hex(EN_FR_TWO_LETTERS_ENTROPY[0]))?,
                    plate02(6, &hex(EN_FR_TWO_LETTERS_ENTROPY[1]))?,
                ],
                accept_seed_language: vec![2],
                ..SeedsCase::default()
            },
        ),
        (
            "m10a_refuse_passphrase_twice",
            "m10a_seat_passphrase_by_position",
            SeedsCase {
                inputs: vec![test_words(0, "p1"), test_words(1, "p3")],
                passphrases: vec![("2".into(), "y".into()), ("B".into(), "z".into())],
                ..SeedsCase::default()
            },
        ),
    ];
    for (name, row, case) in cases {
        out.push(seeds_refusal(name, row, case)?);
    }
    // `--seed-language` with an unknown name.
    out.push(refusal(
        "m10a_refuse_seed_language_unknown",
        "m10a_seeds_0x00_seed_language",
        "seed_language_token",
        json!({ "token": "german" }),
        SeedLanguage::from_token("german")
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default(),
    ));
    // `--word1`.
    for (name, row, j, word, map, seed) in [
        (
            "m10a_refuse_word1_not_in_list",
            "m10a_word1_not_in_list_refused",
            2u32,
            "mooon",
            None,
            None,
        ),
        (
            "m10a_refuse_word1_vs_seat_map",
            "m10a_word1_vs_seatmap_refused",
            1,
            "moon",
            Some(9u8),
            None,
        ),
        (
            "m10a_refuse_word1_vs_seed",
            "m10a_word1_vs_seed_refused",
            0,
            "moon",
            None,
            Some((2usize, 3u8)),
        ),
    ] {
        let text = seeds::check_word1(j, word, map, seed)
            .err()
            .map(|e| e.to_string())
            .ok_or_else(|| Error::Manifest(format!("{name} was accepted")))?;
        out.push(refusal(
            name,
            row,
            "word1",
            json!({ "j": j, "word": word, "seat_map": map, "seed": seed }),
            text,
        ));
    }
    // The reserved-child search with every letter taken (AB I-1).
    {
        let parent =
            seeds::Seed::from_entropy(SeedLanguage::English, &test_entropy(0, "A13", 32), "")?;
        let taken: BTreeSet<u8> = (1..16).collect();
        out.push(refusal(
            "m10a_refuse_bip85_no_free_letter",
            "m10a_bip85_child_ge16_all_taken_refused",
            "bip85_free",
            json!({ "parent_tag": "A13", "taken": taken, "words": 24 }),
            err_text(crate::bip85::first_free_from_16(
                &parent,
                crate::header::ChildLength::Words24,
                &taken,
            ))?,
        ));
    }
    // A BIP-85 path the convention has no child at.
    out.push(refusal(
        "m10a_refuse_bip85_path",
        "m10a_bip85_path_convention",
        "bip85_path",
        json!({ "words": 24, "index": 1u64 << 31 }),
        crate::bip85::bip39_path(24, 1 << 31)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default(),
    ));
    Ok(out)
}

/// Stage B's templates: the spec's hot-seat accept and refuse vectors
/// (spec §5c L3704, L3709) and a 2-of-3 with a hot seat `@3`.
const HOT_ACCEPT: [(&str, u8); 4] = [
    ("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))", 0),
    ("wsh(or_d(pkh(@0),and_v(v:pkh(@1),after(1260000))))", 0),
    (
        "tr(UNSPENDABLE(liana),{and_v(v:pk(@0),older(144)),and_v(v:pk(@1),after(1260000))})",
        0,
    ),
    ("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))", 1),
];

const HOT_REFUSE: [(&str, u8, u8); 5] = [
    (
        "wsh(and_v(v:pk(@0),or_d(pk(@1),and_v(v:pkh(@2),after(1260000)))))",
        1,
        4,
    ),
    (
        "wsh(or_i(and_v(v:pk(@0),pk(@1)),and_v(v:pkh(@2),after(1260000))))",
        0,
        3,
    ),
    ("wsh(pk(@0))", 0, 2),
    (
        "wsh(or_d(thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pkh(@3),after(1260000))))",
        0,
        3,
    ),
    ("tr(@0,pk(@1))", 0, 1),
];

/// A 2-of-3 with a hot seat `@3` behind a short relative lock.
pub const HOT3: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(144))))";

const T: crate::Network = crate::Network::Testnet;

fn hot_walk(text: &str) -> Result<crate::walk::Walk, Error> {
    let t = crate::template::parse_template(text, crate::template::Keys::Synthetic, T)?;
    crate::walk::unit_walk(&t.descriptor)
}

fn hot_test(text: &str, seat: u8) -> Result<Option<u8>, Error> {
    match crate::hot::hot_seat_test(&hot_walk(text)?, seat) {
        Ok(()) => Ok(None),
        Err(Error::HotSeatTest { rule, .. }) => Ok(Some(rule)),
        Err(e) => Err(e),
    }
}

/// The run context of the hot/cold vectors (tip 900,000; a 30-day lead;
/// `create`).
pub fn hot_ctx() -> crate::guard::Ctx {
    crate::guard::Ctx {
        tip: crate::eval::Tip {
            height: 900_000,
            time: 1_700_000_000,
        },
        lead: crate::eval::Lead {
            blocks: 4_320,
            seconds: 2_592_000,
        },
        verb: crate::guard::Verb::Create,
        horizon_years: crate::guard::DEFAULT_HORIZON_YEARS,
        check_all_epochs: false,
    }
}

/// A hot/cold decision at a given tip (library level: [`crate::hot::hot_cold_guard`]
/// with a given `Ctx`, not a `create` run).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HotColdDecision {
    /// The template.
    pub template: String,
    /// Each seat's letter (one letter: one seed).
    pub letters: Vec<u8>,
    /// The hot seat.
    pub hot_seat: Option<u8>,
    /// The tip height.
    pub tip_height: i64,
    /// The tip time.
    pub tip_time: i64,
    /// The minimum lead in blocks.
    pub lead_blocks: i64,
    /// The minimum lead in seconds.
    pub lead_seconds: i64,
    /// The height delta.
    pub delta_height: Option<u32>,
    /// The time delta.
    pub delta_time: Option<u32>,
}

impl HotColdDecision {
    /// The run's context (`create`).
    pub fn ctx(&self) -> crate::guard::Ctx {
        crate::guard::Ctx {
            tip: crate::eval::Tip {
                height: self.tip_height,
                time: self.tip_time,
            },
            lead: crate::eval::Lead {
                blocks: self.lead_blocks,
                seconds: self.lead_seconds,
            },
            verb: crate::guard::Verb::Create,
            horizon_years: crate::guard::DEFAULT_HORIZON_YEARS,
            check_all_epochs: false,
        }
    }

    /// The run's evaluator.
    pub fn evaluator(&self) -> Result<crate::eval::Evaluator, Error> {
        let t =
            crate::template::parse_template(&self.template, crate::template::Keys::Synthetic, T)?;
        let axis = crate::eval::EpochAxis {
            delta_height: self.delta_height,
            delta_time: self.delta_time,
            ..crate::eval::EpochAxis::none()
        };
        crate::eval::Evaluator::new(&t.descriptor, axis, Vec::new())
    }

    /// The hot/cold test without `--hot-cold-seed`.
    pub fn run(&self) -> Result<Vec<String>, Error> {
        crate::hot::hot_cold_guard(
            &self.evaluator()?,
            &lettered(&self.letters),
            self.hot_seat,
            false,
            &self.ctx(),
        )
    }

    /// The outcome as JSON: the lines, or the refusal.
    pub fn outcome(&self) -> Value {
        match self.run() {
            Ok(lines) => json!({ "pass": lines }),
            Err(e) => json!({ "refusal": e.to_string() }),
        }
    }
}

/// The spec's hot/cold vectors at tip time 1,787,000,000 (§5c L4597): seats
/// 0 and 1 one seed, tip height 900,000, a 30-day lead in blocks and a zero
/// lead in seconds. A template time `after()` gets a time delta of
/// 87,000,000 s, which with the zero lead puts the anchored lock at the tip
/// itself at the first receivable epoch (1), where it does not bind (E36, r50
/// I-1: at the tip, not past; the anchor rule shifts a template `after()` to
/// at least the tip plus the lead, so a `create` run cannot have it strictly
/// past).
pub fn hotcold_time_case(template: &str) -> HotColdDecision {
    HotColdDecision {
        template: template.into(),
        letters: vec![0, 0, 1],
        hot_seat: None,
        tip_height: 900_000,
        tip_time: 1_787_000_000,
        lead_blocks: 4_320,
        lead_seconds: 0,
        delta_height: Some(52_560),
        delta_time: template.contains("after(1700000000)").then_some(87_000_000),
    }
}

/// A hot/cold decision at the default tip (900,000, 1,700,000,000) and lead
/// (4,320 blocks, 30 days), no hot seat; a template `after()` gets a
/// 52,560-block height delta. `letters` are by stored seat.
pub fn hotcold_case(template: &str, letters: &[u8]) -> HotColdDecision {
    HotColdDecision {
        template: template.into(),
        letters: letters.to_vec(),
        hot_seat: None,
        tip_height: 900_000,
        tip_time: 1_700_000_000,
        lead_blocks: 4_320,
        lead_seconds: 2_592_000,
        delta_height: template.contains("after(").then_some(52_560),
        delta_time: None,
    }
}

/// `text`'s evaluator with no rows; a template `after()` gets a 52,560-block
/// height delta (spec §4).
pub fn hot_evaluator(text: &str) -> Result<crate::eval::Evaluator, Error> {
    let t = crate::template::parse_template(text, crate::template::Keys::Synthetic, T)?;
    let axis = if text.contains("after(") {
        crate::eval::EpochAxis {
            delta_height: Some(52_560),
            ..crate::eval::EpochAxis::none()
        }
    } else {
        crate::eval::EpochAxis::none()
    };
    crate::eval::Evaluator::new(&t.descriptor, axis, Vec::new())
}

fn lettered(l: &[u8]) -> Vec<crate::hot::SeatKey> {
    l.iter()
        .map(|l| crate::hot::SeatKey {
            letter: Some(*l),
            ..crate::hot::SeatKey::default()
        })
        .collect()
}

fn letter_text(l: u8) -> String {
    crate::header::letter_char(l).to_string()
}

fn entry_text(e: &crate::header::BundleEntry) -> String {
    use crate::header::{AccountSeed, BundleEntry};
    match e {
        BundleEntry::Account {
            seed:
                AccountSeed::Letter {
                    letter,
                    child: Some(c),
                },
            purpose,
            account,
        } => format!(
            "{}/{}/{}:{}:{account}",
            letter_text(*letter),
            c.length.words(),
            c.index,
            purpose.number()
        ),
        other => format!("{other:?}"),
    }
}

fn child_entry(parent: u8, index: u8, child_letter: u8) -> crate::header::BundleEntry {
    use crate::header::{AccountSeed, BundleEntry, Child, ChildLength, Purpose};
    BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: parent,
            child: Some(Child {
                length: ChildLength::Words24,
                index,
                child_letter,
            }),
        },
        purpose: Purpose::Bip86,
        account: 0,
    }
}

fn err_text<T>(r: Result<T, Error>) -> Result<String, Error> {
    match r {
        Ok(_) => Err(Error::Manifest(
            "an M10a refusal vector was accepted".into(),
        )),
        Err(e) => Ok(e.to_string()),
    }
}

/// A hot/cold refusal: name, row, template, letters, hot seat.
type HotColdCase = (
    &'static str,
    &'static str,
    &'static str,
    &'static [u8],
    Option<u8>,
);

/// The hot child `create` takes with `--first-hot-child <parent>` (the
/// history input M10b makes mandatory; spec §5c, r41 M-4), the card's seats
/// taking `seat_letters`: the search from index 0, as with no history.
fn first_hot_child_search(
    parent: &crate::seeds::Seed,
    seat_letters: impl IntoIterator<Item = u8>,
) -> Result<(u32, crate::seeds::Seed), Error> {
    let mut history = crate::hot::HotHistory::none();
    history.first_hot_child = Some(parent.letter());
    let req = crate::history::HotRequest {
        parent,
        length: crate::header::ChildLength::Words24,
        taken: seat_letters
            .into_iter()
            .enumerate()
            .map(|(j, l)| (l, crate::history::TakenBy::Seat(j as u8)))
            .collect(),
        hot_seat: true,
    };
    let plan = crate::history::plan_hot_child(&req, &history)?;
    Ok((
        plan.child.index,
        plan.seed.expect("a seed run derives its child"),
    ))
}

/// Stage B: the hot seat, the hot-child search and the guardrails.
fn hot_vectors() -> Result<Vec<M10aVector>, Error> {
    use crate::header::ChildLength;
    use crate::hot::{self, HotHistory};
    let mut out = Vec::new();
    let vector = |name: &'static str, mut body: Value| {
        body["name"] = json!(name);
        body["trace_rows"] = json!([name]);
        M10aVector {
            name,
            trace_rows: vec![name],
            body,
        }
    };

    // The accept and refuse vectors of the structural test.
    let mut cases = Vec::new();
    for (t, s) in HOT_ACCEPT {
        cases.push(json!({ "template": t, "seat": s, "passes": hot_test(t, s)?.is_none() }));
    }
    out.push(vector(
        "m10a_hot_test_vec_accept",
        json!({ "cases": cases }),
    ));
    let mut cases = Vec::new();
    for (t, s, _) in HOT_REFUSE {
        let rule = hot_test(t, s)?
            .ok_or_else(|| Error::Manifest(format!("{t} @{s} passes the hot-seat test")))?;
        cases.push(json!({
            "template": t,
            "seat": s,
            "rule": rule,
            "refusal": Error::HotSeatTest { seat: s, rule }.to_string(),
        }));
    }
    out.push(vector(
        "m10a_hot_test_vec_refuse",
        json!({ "cases": cases }),
    ));

    // r20 I1: the index search (child 24/0 has K; or 24/0 has B, 24/1 K).
    let mut cases = Vec::new();
    for tag in ["A13", "A139"] {
        let a = test_words(0, tag);
        let b = test_words(1, "b");
        let h = test_words(7, "h");
        let set = read_seeds(&[&a, &b, &h], &SeedOptions::default())?;
        let parent = hot::hot_child_parent(&set, 0, ChildLength::Words24)?;
        let (i, child) = first_hot_child_search(parent, set.seeds.iter().map(|s| s.letter()))?;
        let mut skipped = Vec::new();
        for j in 0..i {
            let l = parent.bip85_child(ChildLength::Words24, j)?.letter();
            skipped.push(json!({ "index": j, "letter": letter_text(l) }));
        }
        let map = hot::with_hot_letter(&[Some(0), Some(1), Some(7), None], 3, child.letter())?;
        let map: Vec<String> = map.iter().map(|l| letter_text(*l)).collect();
        cases.push(json!({
            "parent_tag": tag,
            "seeds": "A,B,H",
            "hot": 3,
            "hot_child": "A:24",
            "first_hot_child": "A",
            "index": i,
            "skipped": skipped,
            "child_letter": letter_text(child.letter()),
            "seat_map": map.join(","),
            "entry": entry_text(&hot::hot_entry(0, &child)?),
        }));
    }
    out.push(vector(
        "m10a_hot_vec_r20i1_index_search",
        json!({ "template": HOT3, "cases": cases }),
    ));

    // A hot child in a 2-of-3 passes both guardrails.
    {
        let set = read_seeds(
            &[
                &test_words(0, "A13"),
                &test_words(1, "b"),
                &test_words(2, "c"),
            ],
            &SeedOptions::default(),
        )?;
        let parent = hot::hot_child_parent(&set, 0, ChildLength::Words24)?;
        let (_, child) = first_hot_child_search(parent, [0, 1, 2])?;
        let seeds = [&set.seeds[0], &set.seeds[1], &set.seeds[2], &child];
        let seats: Vec<hot::SeatKey> = seeds
            .iter()
            .map(|s| hot::SeatKey {
                letter: Some(s.letter()),
                fingerprint: Some(s.master_fingerprint()),
                xpub: None,
            })
            .collect();
        let pass = |r: Result<Vec<String>, Error>| -> Result<&'static str, Error> {
            Ok(if r?.is_empty() { "pass" } else { "warn" })
        };
        let same = pass(hot::same_seed_guard(&hot_walk(HOT3)?, &seats, false))?;
        let children = pass(hot::child_on_cold_seat(Some(&set), &seats, &[], Some(3), T))?;
        let hot_cold = pass(hot::hot_cold_guard(
            &hot_evaluator(HOT3)?,
            &seats,
            Some(3),
            false,
            &hot_ctx(),
        ))?;
        let map: Vec<String> = seats
            .iter()
            .map(|s| letter_text(s.letter.unwrap_or(16)))
            .collect();
        out.push(vector(
            "m10a_guard_vec_hot_child_in_2of3",
            json!({
                "template": HOT3,
                "seeds": "A,B,C",
                "hot": 3,
                "hot_child": "A:24",
                "first_hot_child": "A",
                "hot_seat": 3,
                "seat_map": map.join(","),
                "same_seed": same,
                "children": children,
                "hot_cold": hot_cold,
            }),
        ));
    }

    // Refusals.
    let names = [
        "m10a_refuse_hot_seat_rule4",
        "m10a_refuse_hot_seat_rule3",
        "m10a_refuse_hot_seat_rule2",
        "m10a_refuse_hot_seat_rule3_thresh",
        "m10a_refuse_hot_seat_rule1",
    ];
    for (name, (t, s, _)) in names.into_iter().zip(HOT_REFUSE) {
        out.push(refusal(
            name,
            "m10a_hot_test_rules",
            "hot_seat_test",
            json!({ "template": t, "seat": s }),
            err_text(hot::hot_seat_test(&hot_walk(t)?, s))?,
        ));
    }
    {
        use crate::corpus_m6 as c6;
        let d = c6::keyless(c6::SORTED3);
        let mut h = c6::header(&d, c6::NO_AXIS, c6::none().0, 1, true);
        h.seat_map = crate::header::SeatMap::Written(vec![0, 1, 2]);
        h.bundle = Some(vec![child_entry(0, 0, 1)]);
        let card = c6::raw_card(&h, &c6::conv(&d, None, T));
        let text = err_text(crate::card::decode_string(&card, T))?;
        out.push(refusal(
            "m10a_refuse_bundle_child_seat_not_hot",
            "m10a_hot_bundle_child_seat_fails_test_refused",
            "card",
            json!({ "template": c6::SORTED3, "seat_map": "A,B,C", "bundle": "A/24/0:86:0 (child letter B)", "card": card }),
            text,
        ));
    }
    {
        let parent = crate::seeds::Seed::from_entropy(
            SeedLanguage::English,
            &test_entropy(0, "A13", 32),
            "",
        )?;
        let taken: BTreeSet<u8> = [10, 3, 4, 9, 11].into_iter().collect();
        out.push(refusal(
            "m10a_refuse_hot_child_exhausted",
            "m10a_hotchild_exhausted_refused",
            "hot_child_search",
            json!({ "parent_tag": "A13", "taken": [10, 3, 4, 9, 11], "words": 24 }),
            err_text(hot::hot_child_search(
                &parent,
                ChildLength::Words24,
                &taken,
                &HotHistory::none(),
            ))?,
        ));
    }
    {
        let t = "wsh(multi(2,@0,@1,@2))";
        out.push(refusal(
            "m10a_refuse_same_seed_multi",
            "m10a_guard_same_seed",
            "same_seed",
            json!({ "template": t, "letters": [0, 0, 1] }),
            err_text(hot::same_seed_guard(
                &hot_walk(t)?,
                &lettered(&[0, 0, 1]),
                false,
            ))?,
        ));
    }
    let hot_cold: [HotColdCase; 3] = [
        (
            "m10a_refuse_hot_letter_other_seat",
            "m10a_hotcold_hot_letter_other_seat_refused",
            HOT3,
            &[10, 1, 2, 10],
            Some(3),
        ),
        (
            "m10a_refuse_hot_internal_key",
            "m10a_hotcold_hot_internal_key_refused",
            "tr(@0,{pk(@1),pk(@2)})",
            &[0, 1, 2],
            Some(0),
        ),
        (
            "m10a_refuse_hot_cold_seed",
            "m10a_hotcold_one_template_test",
            "wsh(or_d(pk(@0),and_v(v:multi(2,@1,@2),after(1260000))))",
            &[0, 0, 1],
            None,
        ),
    ];
    for (name, row, t, l, hs) in hot_cold {
        out.push(refusal(
            name,
            row,
            "hot_cold",
            json!({ "template": t, "letters": l, "hot_seat": hs }),
            err_text(hot::hot_cold_guard(
                &hot_evaluator(t)?,
                &lettered(l),
                hs,
                false,
                &hot_ctx(),
            ))?,
        ));
    }
    // The hot child's parent (AB M-5).
    let hcp: [(&str, &str, &[&str], u8); 3] = [
        (
            "m10a_refuse_hot_child_parent_missing",
            "m10a_hotchild_parent_in_seeds",
            &["B/b", "H/h"],
            0,
        ),
        (
            "m10a_refuse_hot_parent_is_child",
            "m10a_hot_parent_cold_seed",
            &["A/A13", "A/A13/24/0"],
            10,
        ),
        (
            "m10a_refuse_hot_parent_shared_letter",
            "m10a_hot_parent_shared_letter_refused",
            &["C/c1", "C/c2"],
            2,
        ),
    ];
    for (name, row, specs, letter) in hcp {
        let words: Vec<Zeroizing<String>> = specs
            .iter()
            .map(|s| SeedSpec((*s).into()).words())
            .collect::<Result<_, _>>()?;
        let refs: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
        let set = read_seeds(&refs, &SeedOptions::default())?;
        out.push(refusal(
            name,
            row,
            "hot_child_parent",
            json!({ "seeds": specs, "letter": letter, "words": 24 }),
            err_text(hot::hot_child_parent(&set, letter, ChildLength::Words24))?,
        ));
    }
    {
        let seeds = ["A/A13"];
        let seats = ["B/b", "A/A13/12/5", "C/c"];
        let words = SeedSpec(seeds[0].into()).words()?;
        let set = read_seeds(&[words.as_str()], &SeedOptions::default())?;
        let keys: Vec<hot::SeatKey> = seats
            .iter()
            .map(|s| {
                let seed = SeedSpec((*s).into()).seed()?;
                Ok(hot::SeatKey {
                    letter: Some(seed.letter()),
                    fingerprint: Some(seed.master_fingerprint()),
                    xpub: None,
                })
            })
            .collect::<Result<_, Error>>()?;
        out.push(refusal(
            "m10a_refuse_child_on_cold_seat",
            "m10a_guard_child_on_cold_seat_refused",
            "child_on_cold_seat",
            json!({ "seeds": seeds, "seats": seats }),
            err_text(hot::child_on_cold_seat(Some(&set), &keys, &[], None, T))?,
        ));
    }
    let tpl = crate::template::parse_template(HOT3, crate::template::Keys::Synthetic, T)?;
    for (name, hot_seat, hot_child) in [
        ("m10a_refuse_hot_needs_hot_child", 3u32, false),
        ("m10a_refuse_hot_flag_seat_fails_test", 0, true),
        ("m10a_refuse_hot_placeholder_unknown", 9, true),
    ] {
        out.push(refusal(
            name,
            "m10a_hot_flag_requires_hot_child",
            "hot_flag",
            json!({ "template": HOT3, "hot": hot_seat, "hot_child": hot_child }),
            err_text(hot::hot_flag_check(&tpl, Some(hot_seat), hot_child))?,
        ));
    }
    // RA stage D (spec §5c L4597, the RA R0's C-1): the hot/cold test at
    // 660 s for path and threshold; RB (spec `e69c7f1`, r43 M-4): "under"
    // closed.
    let case_json = |label: &str, case: &HotColdDecision| json!({ "label": label, "case": serde_json::to_value(case).unwrap_or(Value::Null), "outcome": case.outcome() });
    let decision = |label: &str, older: Option<u32>| {
        let template = match older {
            Some(o) => format!(
                "wsh(or_i(and_v(v:pk(@0),and_v(v:after(1700000000),older({o}))),and_v(v:multi(2,@1,@2),after(1260000))))"
            ),
            None => "wsh(or_i(and_v(v:pk(@0),older(2016)),and_v(v:multi(2,@1,@2),after(1260000))))"
                .to_owned(),
        };
        case_json(label, &hotcold_time_case(&template))
    };
    out.push(vector(
        "m10a_hotcold_vec_time_older2400_passes",
        json!({
            "kind": "hot_cold_decision",
            "cases": [decision("time-axis older(2400)", Some(2400))],
        }),
    ));
    out.push(vector(
        "m10a_hotcold_vec_time_older2016_tie_refused",
        json!({
            "kind": "hot_cold_decision",
            "cases": [
                decision("time-axis older(2016): the tie, under (closed)", Some(2016)),
                decision("time-axis older(2017)", Some(2017)),
                decision("height-axis older(2016)", None),
            ],
        }),
    ));
    // RB stage D (spec §5c L5313-5317, §6 L6720; r44 I-1): the multi-key
    // quorum by §6's definition.
    for (name, label, template, letters) in [
        (
            "m10a_hotcold_vec_multi1_passes",
            "seeds A on @0, B on @1",
            "wsh(multi(1,@0,@1))",
            &[0u8, 1][..],
        ),
        (
            "m10a_hotcold_vec_or_d_pkh_older144_refused",
            "one seed on @0 and @3",
            "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(144))))",
            &[0, 1, 2, 0][..],
        ),
        (
            "m10a_hotcold_vec_dominated_path_passes",
            "one seed on typed @1 and @2 (stored seats 2 and 0)",
            "wsh(or_d(pk(@2),and_v(v:pk(@0),or_i(and_v(v:pk(@1),older(5000)),older(100)))))",
            &[1, 0, 1][..],
        ),
        // RC stage C (spec `9c0dc44`, E40, r52 M-5): σ in both roles, and σ
        // and the quorum seat each the lowest such seat.
        (
            "m10a_hotcold_vec_sigma_in_both_refused",
            "seeds A on @0, B on @1",
            "wsh(and_v(v:pk(@0),or_d(pk(@1),older(144))))",
            &[0, 1][..],
        ),
        (
            "m10a_hotcold_vec_thresh_same_seed_refused",
            "one seed on @0 and @1 (--same-seed)",
            "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))",
            &[0, 0][..],
        ),
    ] {
        out.push(vector(
            name,
            json!({
                "kind": "hot_cold_decision",
                "cases": [case_json(label, &hotcold_case(template, letters))],
            }),
        ));
    }
    Ok(out)
}

// ------------------------------------------------------------- stage C

/// A synthetic seed for a seating case: `"<L>/<tag>"` is
/// [`test_words`]`(L, tag)`; `"<L>/<tag>/<words>/<index>"` is that seed's
/// BIP-85 child (English, no passphrase); a `"#<passphrase>"` suffix on a
/// `"<L>/<tag>"` spec gives the seed that BIP-39 passphrase (the words, and
/// so an ms1 plate, are the same; journeys fix log, E50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedSpec(pub String);

impl SeedSpec {
    /// `test_words(letter, tag)` with the BIP-39 passphrase `passphrase`.
    pub fn with_passphrase(letter: u8, tag: &str, passphrase: &str) -> SeedSpec {
        SeedSpec(format!(
            "{}/{tag}#{passphrase}",
            crate::header::letter_char(letter)
        ))
    }

    /// The spec without its passphrase, and the passphrase ("" for none).
    fn split_passphrase(&self) -> (&str, &str) {
        self.0.split_once('#').unwrap_or((self.0.as_str(), ""))
    }

    /// `test_words(letter, tag)`.
    pub fn tag(letter: u8, tag: &str) -> SeedSpec {
        SeedSpec(format!("{}/{tag}", crate::header::letter_char(letter)))
    }

    /// The child `words`/`index` of `test_words(letter, tag)`.
    pub fn child(letter: u8, tag: &str, words: u32, index: u32) -> SeedSpec {
        SeedSpec(format!(
            "{}/{tag}/{words}/{index}",
            crate::header::letter_char(letter)
        ))
    }

    /// The seed's words.
    pub fn words(&self) -> Result<Zeroizing<String>, Error> {
        let parts: Vec<&str> = self.split_passphrase().0.split('/').collect();
        let bad = || Error::Manifest(format!("seed spec {}", self.0));
        let letter = parts
            .first()
            .and_then(|l| l.chars().next())
            .filter(|c| c.is_ascii_uppercase() && *c <= 'P')
            .map(|c| c as u8 - b'A')
            .ok_or_else(bad)?;
        let tag = parts.get(1).ok_or_else(bad)?;
        let words = test_words(letter, tag);
        match parts.len() {
            2 => Ok(Zeroizing::new(words)),
            4 => {
                let n: u32 = parts[2].parse().map_err(|_| bad())?;
                let i: u32 = parts[3].parse().map_err(|_| bad())?;
                let length = match n {
                    12 => crate::header::ChildLength::Words12,
                    24 => crate::header::ChildLength::Words24,
                    _ => return Err(bad()),
                };
                let parent = seeds::Seed::from_entropy(
                    SeedLanguage::English,
                    &test_entropy(letter, tag, 32),
                    "",
                )?;
                Ok(parent.bip85_child(length, i)?.words_text())
            }
            _ => Err(bad()),
        }
    }

    /// The seed (outside any run: position 0).
    pub fn seed(&self) -> Result<seeds::Seed, Error> {
        let set = read_seeds(&[self.words()?.as_str()], &self.options(1))?;
        set.seeds
            .into_iter()
            .next()
            .ok_or_else(|| Error::Manifest(format!("seed spec {}", self.0)))
    }

    /// The read options giving this spec's passphrase, if any, to the seed
    /// at input position `n`.
    fn options(&self, n: usize) -> SeedOptions {
        let pass = self.split_passphrase().1;
        SeedOptions {
            passphrases: if pass.is_empty() {
                Vec::new()
            } else {
                vec![(PassphraseKey::Position(n), Zeroizing::new(pass.to_owned()))]
            },
            ..SeedOptions::default()
        }
    }
}

/// A plate (or a record) in a seating case: the key of `owner` (the seat's
/// own when `None`) at seat `seat`'s path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySpec {
    /// The seat whose path it is at.
    pub seat: u8,
    /// Whose key; `None` is the seat's owner.
    pub owner: Option<SeedSpec>,
    /// Whether it carries its origin fingerprint.
    pub fingerprint: bool,
    /// Its stub; `None` is the card's.
    pub stub: Option<[u8; 4]>,
    /// A record rather than a plate.
    pub record: bool,
}

impl KeySpec {
    /// The seat owner's plate, with its fingerprint and the card's stub.
    pub fn plate(seat: u8) -> KeySpec {
        KeySpec {
            seat,
            owner: None,
            fingerprint: true,
            stub: None,
            record: false,
        }
    }

    /// The seat owner's record.
    pub fn record(seat: u8) -> KeySpec {
        KeySpec {
            record: true,
            ..KeySpec::plate(seat)
        }
    }

    /// `owner`'s plate at seat `seat`'s path.
    pub fn plate_of(seat: u8, owner: SeedSpec) -> KeySpec {
        KeySpec {
            owner: Some(owner),
            ..KeySpec::plate(seat)
        }
    }
}

/// A seating case: a card built from `template` under the path convention,
/// seat i's key being `owners[i]`'s at its path, and the verb's inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatCase {
    /// The template (typed as stored: first appearance).
    pub template: String,
    /// Each seat's seed.
    pub owners: Vec<SeedSpec>,
    /// The seat map; `None` is the owners' letters.
    pub letters: Option<Vec<u8>>,
    /// Whether the card carries the Fingerprints TLV.
    pub fingerprints: bool,
    /// The seats the card's Pubkeys TLV keys.
    pub keyed: Vec<u8>,
    /// The hot seat's child entry.
    pub hot: Option<crate::seating::HotEntry>,
    /// `--seeds`, in order.
    pub seeds: Vec<SeedSpec>,
    /// `--keys`, in order.
    pub keys: Vec<KeySpec>,
    /// `export --child <n>`.
    pub child: Option<usize>,
    /// The verb.
    pub verb: crate::plates::SeatVerb,
    /// Every seat at one shared origin path, `m/48'/1'/0'/2'` (md1's usual
    /// path, what `upgrade` meets), instead of the convention's.
    pub shared_path: bool,
    /// The network (testnet unless the case says otherwise).
    pub network: crate::Network,
}

const VERBS: [(crate::plates::SeatVerb, &str); 8] = [
    (crate::plates::SeatVerb::Create, "create"),
    (crate::plates::SeatVerb::Upgrade, "upgrade"),
    (crate::plates::SeatVerb::Decode, "decode"),
    (crate::plates::SeatVerb::Verify, "verify"),
    (crate::plates::SeatVerb::Member, "member"),
    (crate::plates::SeatVerb::Address, "address"),
    (crate::plates::SeatVerb::Export, "export"),
    (crate::plates::SeatVerb::ForSpend, "for-spend"),
];

impl SeatCase {
    /// A case with seeds and keys still to add: `owners` by their specs,
    /// a Fingerprints TLV, nothing keyed.
    pub fn new(template: &str, owners: Vec<SeedSpec>, verb: crate::plates::SeatVerb) -> SeatCase {
        SeatCase {
            template: template.into(),
            owners,
            letters: None,
            fingerprints: true,
            keyed: Vec::new(),
            hot: None,
            seeds: Vec::new(),
            keys: Vec::new(),
            child: None,
            verb,
            shared_path: false,
            network: T,
        }
    }

    /// The card.
    pub fn card(&self) -> Result<crate::seating::SeatingCard, Error> {
        use crate::corpus_m6 as c6;
        let mut d = c6::conv(&c6::keyless(&self.template), None, self.network);
        if self.shared_path {
            let h = |value: u32| md_codec::PathComponent {
                hardened: true,
                value,
            };
            d.path_decl.paths = md_codec::PathDeclPaths::Shared(md_codec::OriginPath {
                components: vec![h(48), h(1), h(0), h(2)],
            });
        }
        let paths = self.paths_of(&d)?;
        if self.owners.len() != usize::from(d.n) {
            return Err(Error::Manifest(format!(
                "{} owners for {} seats",
                self.owners.len(),
                d.n
            )));
        }
        let mut fps = Vec::new();
        let mut pks = Vec::new();
        let mut letters = Vec::new();
        for (i, owner) in self.owners.iter().enumerate() {
            let seed = owner.seed()?;
            letters.push(seed.letter());
            fps.push((i as u8, seed.master_fingerprint().to_bytes()));
            if self.keyed.contains(&(i as u8)) {
                let x = seed.xpub_at(&paths[i], self.network)?;
                let mut b = [0u8; 65];
                b[..32].copy_from_slice(x.chain_code.as_bytes());
                b[32..].copy_from_slice(&x.public_key.serialize());
                pks.push((i as u8, b));
            }
        }
        if self.fingerprints {
            d.tlv.fingerprints = Some(fps);
        }
        if !pks.is_empty() {
            d.tlv.pubkeys = Some(pks);
        }
        let seats = crate::card::CardSeats::of_descriptor(&d)?;
        Ok(crate::seating::SeatingCard {
            descriptor: d,
            letters: self.letters.clone().unwrap_or(letters),
            hot: self.hot,
            named: BTreeSet::new(),
            network: self.network,
            // No mr1 card: the seat checks of the policy vectors are
            // hashed under an all-zero set id (journeys r7 R7-2).
            set_id: [0; 8],
            network_given: true,
            rerun: crate::plates::Rerun::Bare,
            seats,
            more_shapes: Vec::new(),
            shape0_seats: None,
            chain: crate::seating::SeatChain::default(),
        })
    }

    fn paths_of(
        &self,
        d: &md_codec::Descriptor,
    ) -> Result<Vec<bitcoin::bip32::DerivationPath>, Error> {
        Ok(crate::card::resolved_paths(d)?
            .iter()
            .map(crate::hot::derivation_path)
            .collect())
    }

    /// The seeds, read and merged.
    pub fn seed_set(&self) -> Result<Option<seeds::SeedSet>, Error> {
        if self.seeds.is_empty() {
            return Ok(None);
        }
        let words: Vec<Zeroizing<String>> = self
            .seeds
            .iter()
            .map(SeedSpec::words)
            .collect::<Result<_, _>>()?;
        let inputs: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
        let mut opts = SeedOptions::default();
        for (k, spec) in self.seeds.iter().enumerate() {
            opts.passphrases.extend(spec.options(k + 1).passphrases);
        }
        Ok(Some(read_seeds(&inputs, &opts)?))
    }

    /// The keys, minted through mk-codec (plates) or written as records and
    /// read back through [`crate::plates::read_key`].
    pub fn key_inputs(&self) -> Result<Vec<crate::plates::KeyInput>, Error> {
        self.key_inputs_for(&self.card()?)
    }

    /// The keys, derived at `card`'s paths (a card the test changed, for
    /// example to divergent origins).
    pub fn key_inputs_for(
        &self,
        card: &crate::seating::SeatingCard,
    ) -> Result<Vec<crate::plates::KeyInput>, Error> {
        let paths = self.paths_of(&card.descriptor)?;
        let stub = crate::plates::card_stub(&card.descriptor)?;
        let mut out = Vec::new();
        for (k, spec) in self.keys.iter().enumerate() {
            let owner = spec
                .owner
                .clone()
                .unwrap_or_else(|| self.owners[usize::from(spec.seat)].clone())
                .seed()?;
            let path = &paths[usize::from(spec.seat)];
            let xpub = owner.xpub_at(path, self.network)?;
            let fp = spec.fingerprint.then(|| owner.master_fingerprint());
            let input = if spec.record {
                let fp = fp.unwrap_or_default();
                crate::plates::parse_record(k + 1, &format!("[{fp}/{path}]{xpub}"))?
            } else {
                let kc =
                    mk_codec::KeyCard::new(vec![spec.stub.unwrap_or(stub)], fp, path.clone(), xpub);
                let strings = mk_codec::encode(&kc).map_err(|e| Error::Manifest(e.to_string()))?;
                let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
                crate::plates::read_key(k + 1, &refs)?
            };
            out.push(input);
        }
        Ok(out)
    }

    /// Runs the seating.
    pub fn run(&self) -> Result<crate::seating::Seating, Error> {
        self.run_on(&self.card()?)
    }

    /// Runs the seating on `card` (a card the test changed).
    pub fn run_on(
        &self,
        card: &crate::seating::SeatingCard,
    ) -> Result<crate::seating::Seating, Error> {
        let set = self.seed_set()?;
        let keys = self.key_inputs_for(card)?;
        let mut inputs = crate::seating::SeatingInputs::new(self.verb);
        inputs.seeds = set.as_ref();
        inputs.keys = &keys;
        inputs.child = self.child.map(|seed| crate::seating::ChildDecl { seed });
        crate::seating::seat(card, &inputs)
    }

    /// The case as JSON.
    pub fn json(&self) -> Value {
        let spec = |s: &SeedSpec| json!(s.0);
        let mut j = json!({
            "template": self.template,
            "owners": self.owners.iter().map(spec).collect::<Vec<_>>(),
            "letters": self.letters.as_ref().map(|l| l.iter().map(|x| crate::header::letter_char(*x).to_string()).collect::<Vec<_>>()),
            "fingerprints": self.fingerprints,
            "keyed": self.keyed,
            "hot": self.hot.map(|h| json!({
                "parent": crate::header::letter_char(h.parent).to_string(),
                "words": h.length.words(),
                "index": h.index,
                "child_letter": crate::header::letter_char(h.child_letter).to_string(),
            })),
            "seeds": self.seeds.iter().map(spec).collect::<Vec<_>>(),
            "keys": self.keys.iter().map(|k| json!({
                "seat": k.seat,
                "owner": k.owner.as_ref().map(spec),
                "fingerprint": k.fingerprint,
                "stub": k.stub.map(|s| crate::plates::stub_hex(&s)),
                "record": k.record,
            })).collect::<Vec<_>>(),
            "child": self.child,
            "verb": VERBS.iter().find(|(v, _)| *v == self.verb).map(|(_, n)| *n),
        });
        if self.shared_path {
            j["shared_path"] = json!(true);
        }
        if self.network != T {
            j["network"] = json!(self.network.to_string());
        }
        j
    }

    /// The case back from [`SeatCase::json`].
    pub fn from_json(j: &Value) -> Result<SeatCase, Error> {
        let bad = |what: &str| Error::Manifest(format!("seating case: {what}"));
        let letter = |v: &Value| -> Result<u8, Error> {
            v.as_str()
                .and_then(|s| s.chars().next())
                .map(|c| c as u8 - b'A')
                .ok_or_else(|| bad("letter"))
        };
        let specs = |v: &Value| -> Result<Vec<SeedSpec>, Error> {
            v.as_array()
                .ok_or_else(|| bad("seed list"))?
                .iter()
                .map(|s| {
                    s.as_str()
                        .map(|s| SeedSpec(s.into()))
                        .ok_or_else(|| bad("seed"))
                })
                .collect()
        };
        let verb = VERBS
            .iter()
            .find(|(_, n)| j["verb"] == *n)
            .map(|(v, _)| *v)
            .ok_or_else(|| bad("verb"))?;
        let letters = match &j["letters"] {
            Value::Null => None,
            v => Some(
                v.as_array()
                    .ok_or_else(|| bad("letters"))?
                    .iter()
                    .map(letter)
                    .collect::<Result<_, _>>()?,
            ),
        };
        let hot = match &j["hot"] {
            Value::Null => None,
            h => Some(crate::seating::HotEntry {
                parent: letter(&h["parent"])?,
                length: if h["words"] == 12 {
                    crate::header::ChildLength::Words12
                } else {
                    crate::header::ChildLength::Words24
                },
                index: h["index"].as_u64().ok_or_else(|| bad("index"))? as u32,
                child_letter: letter(&h["child_letter"])?,
            }),
        };
        let keys = j["keys"]
            .as_array()
            .ok_or_else(|| bad("keys"))?
            .iter()
            .map(|k| {
                let stub = match k["stub"].as_str() {
                    None => None,
                    Some(h) => {
                        let b = hex(h);
                        Some([b[0], b[1], b[2], b[3]])
                    }
                };
                Ok(KeySpec {
                    seat: k["seat"].as_u64().ok_or_else(|| bad("seat"))? as u8,
                    owner: k["owner"].as_str().map(|s| SeedSpec(s.into())),
                    fingerprint: k["fingerprint"].as_bool().unwrap_or(true),
                    stub,
                    record: k["record"].as_bool().unwrap_or(false),
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(SeatCase {
            template: j["template"]
                .as_str()
                .ok_or_else(|| bad("template"))?
                .into(),
            owners: specs(&j["owners"])?,
            letters,
            fingerprints: j["fingerprints"].as_bool().unwrap_or(true),
            keyed: j["keyed"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_u64().map(|x| x as u8))
                        .collect()
                })
                .unwrap_or_default(),
            hot,
            seeds: specs(&j["seeds"])?,
            keys,
            child: j["child"].as_u64().map(|x| x as usize),
            verb,
            shared_path: j["shared_path"].as_bool().unwrap_or(false),
            network: match j["network"].as_str() {
                None => T,
                Some(n) => n.parse().map_err(|_| bad("network"))?,
            },
        })
    }
}

/// A member's BIP 388 policy from a seating (spec §7 `member --as policy`,
/// library level): the seating case, the rows and the slot of member
/// (0, slot).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatPolicyCase {
    /// The seating.
    pub seating: SeatCase,
    /// The card's rows.
    pub rows: Vec<String>,
    /// The member's slot (epoch 0).
    pub slot: usize,
}

impl SeatPolicyCase {
    /// The seating and the member's policy.
    pub fn policy(&self) -> Result<(crate::seating::Seating, crate::render::Bip388Policy), Error> {
        let card = self.seating.card()?;
        let s = self.seating.run_on(&card)?;
        let full = s.filled_descriptor(&card.descriptor)?;
        let rows = self
            .rows
            .iter()
            .map(|r| r.parse())
            .collect::<Result<Vec<crate::eval::Row>, Error>>()?;
        let ev = crate::eval::Evaluator::new(&full, crate::eval::EpochAxis::none(), rows)?;
        let m = ev.member(0, self.slot)?;
        let p = s.bip388_policy(&full, &m, self.seating.network)?;
        Ok((s, p))
    }

    /// The case as JSON.
    pub fn json(&self) -> Value {
        json!({
            "seating": self.seating.json(),
            "rows": self.rows,
            "slot": self.slot,
        })
    }

    /// The case back from [`SeatPolicyCase::json`].
    pub fn from_json(j: &Value) -> Result<SeatPolicyCase, Error> {
        Ok(SeatPolicyCase {
            seating: SeatCase::from_json(&j["seating"])?,
            rows: j["rows"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|r| r.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
            slot: j["slot"].as_u64().unwrap_or(0) as usize,
        })
    }

    /// The outcome as JSON: the policy for display, each seat, the
    /// "not in this member" lines and the registration verdict.
    pub fn outcome(&self) -> Value {
        use crate::render::SeatSource;
        match self.policy() {
            Err(e) => json!({ "error": e.to_string() }),
            Ok((s, p)) => {
                let (template, keys) = p.display_only();
                json!({
                    "template": template,
                    "keys": keys,
                    "card_only": p.card_only(),
                    "seats": p.seats().iter().map(|x| json!({
                        "card": x.card,
                        "source": match x.source {
                            SeatSource::Seeded | SeatSource::Plated(_) => "seated",
                            SeatSource::CardOnly => "card-only",
                            SeatSource::Dropped => "dropped",
                        },
                        "counts": x.counts,
                        "key_info": x.key_info,
                        "seat_check": x.seat_check,
                    })).collect::<Vec<_>>(),
                    "not_in_member": s.not_in_member(&p),
                    "registration": match p.for_registration() {
                        Ok(_) => "registrable".to_owned(),
                        Err(e) => e.to_string(),
                    },
                })
            }
        }
    }
}

/// A letters case: `create`'s or `upgrade`'s letter check over keys of
/// `owners` at the convention paths of a `multi` of that size.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LettersCase {
    /// Each seat's key's seed.
    pub owners: Vec<SeedSpec>,
    /// Whether the keys (records or plates) carry their origin fingerprint.
    pub key_fingerprints: bool,
    /// `--seeds`.
    pub seeds: Vec<SeedSpec>,
    /// `--seat-map`.
    pub seat_map: Option<Vec<u8>>,
    /// `--word1`, by stored seat.
    pub word1: Vec<(u8, String)>,
    /// `--accept-typed-letter`, by stored seat.
    pub accept_typed: Vec<u8>,
    /// The Fingerprints TLV (not `--no-fingerprints`).
    pub fingerprints: bool,
    /// `upgrade`.
    pub upgrade: bool,
}

impl LettersCase {
    fn template(&self) -> String {
        format!(
            "wsh(multi(1,{}))",
            (0..self.owners.len())
                .map(|i| format!("@{i}"))
                .collect::<Vec<_>>()
                .join(",")
        )
    }

    /// Runs the check.
    pub fn run(&self) -> Result<crate::seating::CreateLetters, Error> {
        let case = SeatCase::new(
            &self.template(),
            self.owners.clone(),
            crate::plates::SeatVerb::Create,
        );
        let card = case.card()?;
        let paths = card.paths()?;
        let mut seats = Vec::new();
        for (i, o) in self.owners.iter().enumerate() {
            let seed = o.seed()?;
            seats.push(crate::seating::CreateSeat {
                path: paths[i].clone(),
                xpub: seed.xpub_at(&paths[i], T)?,
                fingerprint: self.key_fingerprints.then(|| seed.master_fingerprint()),
                typed: i as u32,
            });
        }
        let set = SeatCase {
            seeds: self.seeds.clone(),
            ..case
        }
        .seed_set()?;
        let inputs = crate::seating::LetterInputs {
            seeds: set.as_ref(),
            seat_map: self.seat_map.clone(),
            word1: self.word1.iter().cloned().collect(),
            accept_typed: self.accept_typed.iter().copied().collect(),
            fingerprints: self.fingerprints,
            upgrade: self.upgrade,
            md1_declared: BTreeSet::new(),
            md1_keyed: BTreeSet::new(),
            network: T,
            seat_line_letters: BTreeSet::new(),
            record_letters: BTreeMap::new(),
            skip_seat: None,
            chain_kept: BTreeSet::new(),
        };
        crate::seating::create_letters(&seats, &inputs)
    }

    /// The case as JSON.
    pub fn json(&self) -> Value {
        json!({
            "owners": self.owners.iter().map(|s| s.0.clone()).collect::<Vec<_>>(),
            "key_fingerprints": self.key_fingerprints,
            "seeds": self.seeds.iter().map(|s| s.0.clone()).collect::<Vec<_>>(),
            "seat_map": self.seat_map.as_ref().map(|m| m.iter().map(|l| crate::header::letter_char(*l).to_string()).collect::<Vec<_>>()),
            "word1": self.word1.iter().map(|(i, w)| json!({ "seat": i, "word": w })).collect::<Vec<_>>(),
            "accept_typed": self.accept_typed,
            "fingerprints": self.fingerprints,
            "upgrade": self.upgrade,
        })
    }

    /// The case back from [`LettersCase::json`].
    pub fn from_json(j: &Value) -> Result<LettersCase, Error> {
        let bad = |what: &str| Error::Manifest(format!("letters case: {what}"));
        let specs = |v: &Value| -> Result<Vec<SeedSpec>, Error> {
            v.as_array()
                .ok_or_else(|| bad("seed list"))?
                .iter()
                .map(|s| {
                    s.as_str()
                        .map(|s| SeedSpec(s.into()))
                        .ok_or_else(|| bad("seed"))
                })
                .collect()
        };
        let letter = |v: &Value| -> Result<u8, Error> {
            v.as_str()
                .and_then(|s| s.chars().next())
                .map(|c| c as u8 - b'A')
                .ok_or_else(|| bad("letter"))
        };
        Ok(LettersCase {
            owners: specs(&j["owners"])?,
            key_fingerprints: j["key_fingerprints"].as_bool().unwrap_or(false),
            seeds: specs(&j["seeds"])?,
            seat_map: match &j["seat_map"] {
                Value::Null => None,
                v => Some(
                    v.as_array()
                        .ok_or_else(|| bad("seat map"))?
                        .iter()
                        .map(letter)
                        .collect::<Result<_, _>>()?,
                ),
            },
            word1: j["word1"]
                .as_array()
                .ok_or_else(|| bad("word1"))?
                .iter()
                .map(|w| {
                    Ok((
                        w["seat"].as_u64().ok_or_else(|| bad("word1 seat"))? as u8,
                        w["word"]
                            .as_str()
                            .ok_or_else(|| bad("word1 word"))?
                            .to_string(),
                    ))
                })
                .collect::<Result<_, Error>>()?,
            accept_typed: j["accept_typed"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_u64().map(|x| x as u8))
                        .collect()
                })
                .unwrap_or_default(),
            fingerprints: j["fingerprints"].as_bool().unwrap_or(true),
            upgrade: j["upgrade"].as_bool().unwrap_or(false),
        })
    }
}

/// A §4 rule case on explicit paths (the convention never shares one): a
/// key per `(owner, path)`, slots per `(path, declared fingerprint)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleCase {
    /// Each slot's path and whether it declares its owner's fingerprint.
    pub slots: Vec<(String, Option<SeedSpec>)>,
    /// Each key's owner, path and whether it carries its fingerprint.
    pub keys: Vec<(SeedSpec, String, bool)>,
    /// `@i=` bindings: seat → key index.
    pub bindings: Vec<(u8, usize)>,
    /// The verb.
    pub verb: crate::plates::SeatVerb,
}

impl RuleCase {
    fn build(&self) -> Result<(Vec<crate::plates::Slot>, Vec<crate::plates::KeyInput>), Error> {
        use std::str::FromStr;
        let path = |p: &str| {
            bitcoin::bip32::DerivationPath::from_str(p)
                .map_err(|e| Error::Manifest(format!("rule case path {p}: {e}")))
        };
        let mut slots = Vec::new();
        for (i, (p, f)) in self.slots.iter().enumerate() {
            slots.push(crate::plates::Slot {
                seat: i as u8,
                path: path(p)?,
                fingerprint: match f {
                    Some(s) => Some(s.seed()?.master_fingerprint()),
                    None => None,
                },
            });
        }
        let mut keys = Vec::new();
        for (k, (o, p, fp)) in self.keys.iter().enumerate() {
            let seed = o.seed()?;
            let p = path(p)?;
            keys.push(crate::plates::KeyInput {
                position: k + 1,
                source: crate::plates::KeySource::Plate {
                    stubs: vec![[0; 4]],
                },
                fingerprint: fp.then(|| seed.master_fingerprint()),
                xpub: seed.xpub_at(&p, T)?,
                path: p,
            });
        }
        Ok((slots, keys))
    }

    /// Runs the rule (and the bindings, when any): the first refusal.
    pub fn run(&self) -> Result<(), Error> {
        let (slots, keys) = self.build()?;
        let refs: Vec<&crate::plates::KeyInput> = keys.iter().collect();
        if self.bindings.is_empty() {
            let r = crate::plates::seat_keys(&slots, &refs, T, self.verb.is_recovery())?;
            // The other seats' keys are the plates the rule seats (an
            // all-zero set id: no mr1 card here).
            let n = slots
                .iter()
                .map(|sl| usize::from(sl.seat) + 1)
                .max()
                .unwrap_or(0);
            let check = |seat: u8, x: &bitcoin::bip32::Xpub| -> Result<String, Vec<u8>> {
                let mut keys: Vec<Option<bitcoin::bip32::Xpub>> = vec![None; n];
                for (&j, &k) in &r.filled {
                    keys[usize::from(j)] = Some(refs[k].xpub);
                }
                keys[usize::from(seat)] = Some(*x);
                let missing: Vec<u8> = (0..n as u8)
                    .filter(|j| keys[usize::from(*j)].is_none())
                    .collect();
                if !missing.is_empty() {
                    return Err(missing);
                }
                let all: Vec<bitcoin::bip32::Xpub> = keys.into_iter().flatten().collect();
                Ok(crate::render::seat_check_xpubs(&[0; 8], seat, &all))
            };
            return r.check(&refs, &slots, &check);
        }
        let b: BTreeMap<u8, usize> = self.bindings.iter().copied().collect();
        crate::plates::check_bindings(&slots, &refs, &b, &[], T, self.verb).map(|_| ())
    }

    /// The case as JSON.
    pub fn json(&self) -> Value {
        json!({
            "slots": self.slots.iter().map(|(p, f)| json!({ "path": p, "fingerprint_of": f.as_ref().map(|s| s.0.clone()) })).collect::<Vec<_>>(),
            "keys": self.keys.iter().map(|(o, p, f)| json!({ "owner": o.0, "path": p, "fingerprint": f })).collect::<Vec<_>>(),
            "bindings": self.bindings.iter().map(|(s, k)| json!({ "seat": s, "key": k })).collect::<Vec<_>>(),
            "verb": VERBS.iter().find(|(v, _)| *v == self.verb).map(|(_, n)| *n),
        })
    }

    /// The case back from [`RuleCase::json`].
    pub fn from_json(j: &Value) -> Result<RuleCase, Error> {
        let bad = |what: &str| Error::Manifest(format!("rule case: {what}"));
        let arr = |k: &str| j[k].as_array().cloned().ok_or_else(|| bad(k));
        Ok(RuleCase {
            slots: arr("slots")?
                .iter()
                .map(|s| {
                    Ok((
                        s["path"]
                            .as_str()
                            .ok_or_else(|| bad("slot path"))?
                            .to_string(),
                        s["fingerprint_of"].as_str().map(|x| SeedSpec(x.into())),
                    ))
                })
                .collect::<Result<_, Error>>()?,
            keys: arr("keys")?
                .iter()
                .map(|k| {
                    Ok((
                        SeedSpec(k["owner"].as_str().ok_or_else(|| bad("owner"))?.into()),
                        k["path"]
                            .as_str()
                            .ok_or_else(|| bad("key path"))?
                            .to_string(),
                        k["fingerprint"].as_bool().unwrap_or(false),
                    ))
                })
                .collect::<Result<_, Error>>()?,
            bindings: arr("bindings")?
                .iter()
                .map(|b| {
                    Ok((
                        b["seat"].as_u64().ok_or_else(|| bad("seat"))? as u8,
                        b["key"].as_u64().ok_or_else(|| bad("key"))? as usize,
                    ))
                })
                .collect::<Result<_, Error>>()?,
            verb: VERBS
                .iter()
                .find(|(_, n)| j["verb"] == *n)
                .map(|(v, _)| *v)
                .ok_or_else(|| bad("verb"))?,
        })
    }
}

fn keyed_card(fingerprints: bool, verb: crate::plates::SeatVerb, seeds: Vec<SeedSpec>) -> SeatCase {
    let mut c = SeatCase::new(
        "wsh(multi(2,@0,@1,@2))",
        vec![
            SeedSpec::tag(0, "a"),
            SeedSpec::tag(1, "b"),
            SeedSpec::tag(2, "c"),
        ],
        verb,
    );
    c.keyed = vec![0];
    c.fingerprints = fingerprints;
    c.seeds = seeds;
    c
}

/// Stage C: plates, stubs, the §4 rule, seating, letters at `create`.
fn seating_vectors() -> Result<Vec<M10aVector>, Error> {
    use crate::plates::SeatVerb as V;
    let a = || SeedSpec::tag(0, "a");
    let a2 = || SeedSpec::tag(0, "a-prime");
    let b = || SeedSpec::tag(1, "b");
    let c = || SeedSpec::tag(2, "c");
    let c2 = || SeedSpec::tag(2, "c-prime");
    let m3 = |verb| SeatCase::new("wsh(multi(2,@0,@1,@2))", vec![a(), b(), c()], verb);
    let mut out = Vec::new();

    // The keyed-card family (spec §5c L3191).
    let family = [
        (
            "fingerprints; verify --seeds B,C",
            keyed_card(true, V::Verify, vec![b(), c()]),
        ),
        (
            "no fingerprints; verify --seeds A',B,C",
            keyed_card(false, V::Verify, vec![a2(), b(), c()]),
        ),
        (
            "no fingerprints; export --seeds A',B,C",
            keyed_card(false, V::Export, vec![a2(), b(), c()]),
        ),
        (
            "fingerprints; verify --seeds A',B,C",
            keyed_card(true, V::Verify, vec![a2(), b(), c()]),
        ),
        (
            "fingerprints; verify --seeds A,B,C",
            keyed_card(true, V::Verify, vec![a(), b(), c()]),
        ),
        (
            "fingerprints; member --for-spend --seeds A,B",
            keyed_card(true, V::ForSpend, vec![a(), b()]),
        ),
    ];
    let mut cases = Vec::new();
    for (label, case) in family {
        cases.push(match case.run() {
            Ok(s) => json!({
                "label": label,
                "case": case.json(),
                "outcome": "pass",
                "fillers": s.seats.iter().map(|f| f.as_ref().map(|f| f.filler.text()).unwrap_or("-".into())).collect::<Vec<_>>(),
                "confirmations": s.confirmation_report(),
                "set_aside": s.set_aside,
            }),
            Err(e) => json!({
                "label": label,
                "case": case.json(),
                "outcome": "refused",
                "refusal": e.to_string(),
            }),
        });
    }
    let name = "m10a_seat_vec_a0_keyed_card";
    out.push(M10aVector {
        name,
        trace_rows: vec![name],
        body: json!({ "name": name, "trace_rows": [name], "cases": cases }),
    });

    // A keyed seat on a shared origin path, the whole kit given (the M10a
    // fold, CD I-3).
    let mut cases = Vec::new();
    for verb in [V::Verify, V::Member, V::Export] {
        let mut case = keyed_card(true, verb, vec![]);
        case.shared_path = true;
        case.keys = vec![KeySpec::plate(0), KeySpec::plate(1), KeySpec::plate(2)];
        let s = case.run()?;
        cases.push(json!({
            "case": case.json(),
            "fillers": s.seats.iter().map(|f| f.as_ref().map(|f| f.filler.text()).unwrap_or("-".into())).collect::<Vec<_>>(),
            "set_aside": s.set_aside,
            "count": s.count().to_string(),
        }));
    }
    let name = "m10a_seat_vec_a0_shared_path";
    let row = "m10a_seat_a0_shared_path_plates";
    out.push(M10aVector {
        name,
        trace_rows: vec![row],
        body: json!({ "name": name, "trace_rows": [row], "cases": cases }),
    });

    // A plate whose fingerprint differs from the card's: a loud warning in
    // a recovery verb, never a block (spec §4; the M10a fold, r2-I-1).
    let mut cases = Vec::new();
    for verb in [V::ForSpend, V::Export] {
        let mut case = m3(verb);
        case.keys = vec![
            KeySpec::plate(0),
            KeySpec::plate(1),
            KeySpec::plate_of(2, SeedSpec::tag(2, "c-other")),
        ];
        let s = case.run()?;
        cases.push(json!({
            "case": case.json(),
            "fillers": s.seats.iter().map(|f| f.as_ref().map(|f| f.filler.text()).unwrap_or("-".into())).collect::<Vec<_>>(),
            "warnings": s.warnings,
            "fingerprint_disputed": s.fingerprint_disputed,
        }));
    }
    let name = "m10a_seat_vec_plate_fingerprint_differs";
    let row = "m10a_seat_vec_plate_fingerprint_differs_replay";
    out.push(M10aVector {
        name,
        trace_rows: vec![row],
        body: json!({ "name": name, "trace_rows": [row], "cases": cases }),
    });

    // Seating refusals.
    let seat_refusal =
        |name: &'static str, row: &'static str, case: SeatCase| -> Result<M10aVector, Error> {
            let text = err_text(case.run())?;
            Ok(refusal(name, row, "seating", case.json(), text))
        };
    let hot = |verb, fingerprints| {
        let mut s = SeatCase::new(
            HOT3,
            vec![
                SeedSpec::tag(0, "A13"),
                b(),
                c(),
                SeedSpec::child(0, "A13", 24, 0),
            ],
            verb,
        );
        s.hot = Some(crate::seating::HotEntry {
            parent: 0,
            length: crate::header::ChildLength::Words24,
            index: 0,
            child_letter: 10,
        });
        s.fingerprints = fingerprints;
        s
    };
    out.push(seat_refusal(
        "m10a_refuse_seat_keyed_mismatch",
        "m10a_seat_a0_mismatch_refused",
        keyed_card(false, V::Verify, vec![a2(), b(), c()]),
    )?);
    out.push(seat_refusal(
        "m10a_refuse_seat_keyed_needs_fingerprint",
        "m10a_seat_a0_keyed_needs_fingerprint",
        keyed_card(true, V::Member, vec![a2(), b(), c()]),
    )?);
    let mut s = m3(V::Verify);
    s.seeds = vec![a(), b()];
    out.push(seat_refusal(
        "m10a_refuse_seat_missing",
        "m10a_seat_on_card_as_written",
        s,
    )?);
    let mut s = hot(V::Verify, false);
    s.seeds = vec![
        SeedSpec::tag(0, "A13"),
        b(),
        c(),
        SeedSpec::tag(10, "k-other"),
    ];
    out.push(seat_refusal(
        "m10a_refuse_seat_candidates",
        "m10a_seat_candidates_refused_text",
        s,
    )?);
    let mut s = m3(V::Address);
    s.fingerprints = false;
    s.seeds = vec![a(), b(), c(), c2()];
    out.push(seat_refusal(
        "m10a_refuse_seat_shared_letter_no_fingerprints",
        "m10a_seat_shared_letter_no_tlv_refused",
        s,
    )?);
    {
        let i = SeedSpec::tag(8, "i");
        let mut s = SeatCase::new(
            "wsh(multi(2,@0,@1,@2,@3,@4))",
            vec![a(), b(), c(), i.clone(), SeedSpec::tag(8, "i2")],
            V::Member,
        );
        s.letters = Some(vec![0, 1, 2, 12, 8]);
        s.seeds = vec![i];
        s.keys = vec![KeySpec::plate(0), KeySpec::plate(1), KeySpec::plate(2)];
        out.push(seat_refusal(
            "m10a_refuse_seat_fingerprint_over_letter",
            "m10a_seat_prec_e_refused_hand_out",
            s,
        )?);
    }
    let mut s = m3(V::Verify);
    s.seeds = vec![a(), b(), c2()];
    out.push(seat_refusal(
        "m10a_refuse_seat_no_fingerprint_match",
        "m10a_seat_no_fp_match_refused",
        s,
    )?);
    let mut s = m3(V::Verify);
    s.fingerprints = false;
    s.seeds = vec![a(), b(), c2()];
    s.keys = vec![KeySpec::plate(2)];
    out.push(seat_refusal(
        "m10a_refuse_seat_seed_plate_disagree",
        "m10a_seat_seed_plate_once",
        s,
    )?);
    let mut s = m3(V::Member);
    s.fingerprints = false;
    s.seeds = vec![a(), b(), c()];
    out.push(seat_refusal(
        "m10a_refuse_seat_unconfirmed",
        "m10a_seat_member_address_all_confirmed",
        s,
    )?);
    let mut s = m3(V::Member);
    s.seeds = vec![a(), b()];
    s.keys = vec![KeySpec {
        stub: Some([1, 2, 3, 4]),
        ..KeySpec::plate(2)
    }];
    out.push(seat_refusal(
        "m10a_refuse_stub_mismatch",
        "m10a_stub_mismatch_refused",
        s,
    )?);
    let mut s = m3(V::Verify);
    s.keys = vec![
        KeySpec::plate(0),
        KeySpec::plate(1),
        KeySpec::plate(2),
        KeySpec {
            fingerprint: false,
            ..KeySpec::plate_of(1, SeedSpec::tag(1, "old-b"))
        },
    ];
    out.push(seat_refusal(
        "m10a_refuse_seating_rule_surplus",
        "m10a_seat_rule_failure_named",
        s,
    )?);
    let mut s = m3(V::Export);
    s.seeds = vec![a(), b()];
    s.keys = vec![KeySpec::record(2)];
    out.push(seat_refusal(
        "m10a_refuse_record_in_export",
        "m10a_record_keys_only_create_upgrade_decode_verify",
        s,
    )?);
    let mut s = m3(V::Member);
    s.fingerprints = false;
    s.seeds = vec![a(), b()];
    s.keys = vec![KeySpec::record(2)];
    out.push(seat_refusal(
        "m10a_refuse_record_supplies_no_key",
        "m10a_record_confirms_only_in_member_address",
        s,
    )?);
    let mut s = m3(V::Verify);
    s.keys = vec![KeySpec::plate(0), KeySpec::plate(0)];
    out.push(seat_refusal(
        "m10a_refuse_duplicate_key",
        "m10a_seat_duplicate_keys_refused",
        s,
    )?);

    // Letters at `create` and `upgrade`.
    let letters_refusal =
        |name: &'static str, row: &'static str, case: LettersCase| -> Result<M10aVector, Error> {
            let text = err_text(case.run())?;
            Ok(refusal(name, row, "letters", case.json(), text))
        };
    let lc = |owners: Vec<SeedSpec>| LettersCase {
        owners,
        key_fingerprints: true,
        fingerprints: true,
        ..LettersCase::default()
    };
    let mut l = lc(vec![a(), b(), c()]);
    l.seeds = vec![a(), b()];
    out.push(letters_refusal(
        "m10a_refuse_letter_no_seed",
        "m10a_letter_from_seeds_at_path",
        l,
    )?);
    let mut l = lc(vec![a(), b(), c()]);
    l.seeds = vec![a(), b(), c(), a2()];
    out.push(letters_refusal(
        "m10a_refuse_letter_two_seeds",
        "m10a_letter_two_seeds_refused",
        l,
    )?);
    let mut l = lc(vec![a(), a(), c()]);
    l.seat_map = Some(vec![0, 1, 2]);
    out.push(letters_refusal(
        "m10a_refuse_letter_fingerprint_disagree",
        "m10a_letter_fp_disagree_refused",
        l,
    )?);
    let mut l = lc(vec![a(), b()]);
    l.key_fingerprints = false;
    l.fingerprints = false;
    l.seat_map = Some(vec![0, 1]);
    out.push(letters_refusal(
        "m10a_refuse_letter_typed_unconfirmed",
        "m10a_letter_typed_nofp_refused",
        l,
    )?);
    let mut l = lc(vec![a(), SeedSpec::tag(2, "c1"), SeedSpec::tag(2, "c2")]);
    l.seeds = vec![a(), SeedSpec::tag(2, "c1"), SeedSpec::tag(2, "c2")];
    l.upgrade = true;
    l.fingerprints = false;
    out.push(letters_refusal(
        "m10a_refuse_upgrade_shared_letter_no_fingerprints",
        "m10a_upgrade_shared_letter_by_fp",
        l,
    )?);
    let mut l = lc(vec![a(), b()]);
    l.key_fingerprints = false;
    l.seeds = vec![a()];
    l.seat_map = Some(vec![0, 1]);
    out.push(letters_refusal(
        "m10a_refuse_seat_fingerprint_unknown",
        "m10a_seat_unknown_fp_refused",
        l,
    )?);
    let mut l = lc(vec![a(), b()]);
    l.seeds = vec![a(), b()];
    l.seat_map = Some(vec![0, 2]);
    out.push(letters_refusal(
        "m10a_refuse_seat_map_disagrees_seed",
        "m10a_letter_from_seeds_at_path",
        l,
    )?);

    // The §4 rule and bindings on explicit paths.
    let rule_refusal =
        |name: &'static str, row: &'static str, case: RuleCase| -> Result<M10aVector, Error> {
            let text = err_text(case.run())?;
            Ok(refusal(name, row, "rule", case.json(), text))
        };
    let p = "m/48'/1'/0'/2'";
    let q = "m/48'/1'/1'/2'";
    let shared = |bindings: Vec<(u8, usize)>, verb| RuleCase {
        slots: vec![(p.into(), None), (q.into(), None), (q.into(), None)],
        keys: vec![
            (a(), p.into(), false),
            (b(), q.into(), false),
            (c(), q.into(), false),
        ],
        bindings,
        verb,
    };
    // Which of B and C the rule seats at @1 (the lower 33-byte key).
    let lo = {
        let (_, keys) = shared(vec![], V::Verify).build()?;
        if keys[1].key_bytes() < keys[2].key_bytes() {
            1
        } else {
            2
        }
    };
    let swapped = vec![(0, 0), (1, 3 - lo), (2, lo)];
    out.push(rule_refusal(
        "m10a_refuse_binding_differs",
        "m10a_seat_binding_differs_refused",
        shared(swapped.clone(), V::Member),
    )?);
    out.push(rule_refusal(
        "m10a_refuse_rule_seats_differently",
        "m10a_seat_create_rule_differs_refused",
        shared(swapped, V::Create),
    )?);
    out.push(rule_refusal(
        "m10a_refuse_binding_not_satisfying",
        "m10a_seat_binding_differs_refused",
        shared(vec![(0, 1), (1, 0), (2, 2)], V::Address),
    )?);
    out.push(rule_refusal(
        "m10a_refuse_seating_rule_missing",
        "m10a_seat_rule_failure_named",
        RuleCase {
            slots: vec![(p.into(), None), (q.into(), None)],
            keys: vec![(a(), p.into(), false)],
            ..RuleCase::default()
        },
    )?);
    out.push(rule_refusal(
        "m10a_refuse_seating_rule_conflict",
        "m10a_seat_rule_failure_named",
        RuleCase {
            slots: vec![(p.into(), Some(a())), (p.into(), Some(a()))],
            keys: vec![(a(), p.into(), true)],
            ..RuleCase::default()
        },
    )?);
    out.push(rule_refusal(
        "m10a_refuse_binding_refused",
        "m10a_bindings_invalid_refused",
        shared(vec![(0, 5)], V::Member),
    )?);
    out.push(refusal(
        "m10a_refuse_try_seatings_bound",
        "m10a_seat_recovery_fp_mismatch_warn",
        "bound",
        json!({ "count": 30, "k": crate::plates::DEFAULT_K }),
        err_text(crate::plates::check_bound(30, crate::plates::DEFAULT_K))?,
    ));
    out.push(refusal(
        "m10a_refuse_key_input",
        "m10a_record_keys_only_create_upgrade_decode_verify",
        "read_key",
        json!({ "strings": ["[d34db33f/48h/1h/0h/2h]nothing"] }),
        err_text(crate::plates::read_key(
            1,
            &["[d34db33f/48h/1h/0h/2h]nothing"],
        ))?,
    ));
    // RA stage D (spec §7 `member` L6841-6855): the member's policy, per
    // signing device.
    let keyed = |network: crate::Network, template: &str, verb: V, seeds: Vec<SeedSpec>| {
        let mut c = SeatCase::new(
            template,
            vec![
                SeedSpec::tag(0, "a"),
                SeedSpec::tag(1, "b"),
                SeedSpec::tag(2, "c"),
            ],
            verb,
        );
        c.keyed = vec![0, 1, 2];
        c.seeds = seeds;
        c.network = network;
        c
    };
    for (name, case) in [
        (
            "m10a_seat_policy_vec_fully_keyed_2of3",
            SeatPolicyCase {
                seating: keyed(
                    crate::Network::Main,
                    "wsh(multi(2,@0,@1,@2))",
                    V::Member,
                    vec![SeedSpec::tag(0, "a"), SeedSpec::tag(1, "b")],
                ),
                rows: Vec::new(),
                slot: 0,
            },
        ),
        (
            "m10a_seat_policy_vec_signet_tpub",
            SeatPolicyCase {
                seating: keyed(
                    crate::Network::Signet,
                    "wsh(multi(2,@0,@1,@2))",
                    V::Member,
                    vec![SeedSpec::tag(0, "a"), SeedSpec::tag(1, "b")],
                ),
                rows: Vec::new(),
                slot: 0,
            },
        ),
        (
            "m10a_seat_policy_vec_dropped_seat_refused",
            SeatPolicyCase {
                seating: keyed(
                    T,
                    "wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),older(52560))))",
                    V::ForSpend,
                    vec![SeedSpec::tag(0, "a")],
                ),
                rows: vec!["off keep".into()],
                slot: 1,
            },
        ),
    ] {
        out.push(M10aVector {
            name,
            trace_rows: vec![name],
            body: json!({
                "name": name,
                "trace_rows": [name],
                "kind": "seat_policy",
                "case": case.json(),
                "outcome": case.outcome(),
            }),
        });
    }
    Ok(out)
}

// ---- Stage D: kits by role ---------------------------------------------------

/// The hot child of a [`KitCase`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KitHotSpec {
    /// The hot seat (`None`: `--hot-child` without `--hot`).
    pub seat: Option<u8>,
    /// The parent's letter.
    pub parent: String,
    /// The BIP-85 index (24-word children).
    pub index: u32,
    /// The child's own letter.
    pub child_letter: String,
    /// The parent's fingerprint for the creator's kit note, if printed.
    #[serde(default)]
    pub parent_fingerprint: Option<String>,
    /// Whether the run gave the parent a passphrase (journeys r4 R4-17).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub parent_passphrase: bool,
}

/// One kits run: a template, its seat letters and the `--role` values.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KitCase {
    /// The template.
    pub template: String,
    /// The rows (`keep open`, …); none: slot 0 only.
    #[serde(default)]
    pub rows: Vec<String>,
    /// The seat letters.
    pub letters: Vec<String>,
    /// Each seat's master fingerprint (hex), when known.
    #[serde(default)]
    pub fingerprints: Vec<Option<String>>,
    /// The seats the Pubkeys TLV keys.
    #[serde(default)]
    pub keyed: Vec<u8>,
    /// The hot child.
    #[serde(default)]
    pub hot: Option<KitHotSpec>,
    /// The bundle entries (`A:84:0`, `held:84:0`, `A/24/1:86:0`).
    #[serde(default)]
    pub bundle: Vec<String>,
    /// The `--role` values.
    pub roles: Vec<String>,
    /// `create` or `upgrade`.
    pub verb: String,
    /// The tip height (the time follows at 600 s a block from 900,000 at
    /// 1,700,000,000).
    pub tip_height: i64,
    /// Whether the card carries the Fingerprints TLV.
    pub card_fingerprints: bool,
    /// The set id printed on the extra plates.
    pub set_id: String,
    /// The card digest.
    pub digest: String,
    /// `--heir-holds-hot-path`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub heir_holds_hot_path: bool,
    /// The tip time, when not the one the height gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip_time: Option<i64>,
    /// The minimum lead in seconds, when not 30 days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_seconds: Option<i64>,
    /// The height delta, when the case gives the epoch axis itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_height: Option<u32>,
    /// The time delta, when the case gives the epoch axis itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_time: Option<u32>,
    /// `--first-hot-child <letter>`, the history input the case's `create`
    /// form passes (spec §5c, r42 M-4: every `--hot-child` vector carries
    /// it). The kits do not read it: the hot child is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_hot_child: Option<String>,
    /// Each string of the card as typed, its length in characters with the
    /// `mr1`, in chunk-index order: the input of the digest line's "card
    /// length" words (spec §3 *Card length*, test vectors; a placeholder
    /// card, so the lengths are the case's own inputs). Empty: no length,
    /// as the other kit vectors, which pin a kit written before the rule.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card_lengths: Vec<usize>,
    /// The `--heir-card` values (`bob=executor:carol`). Empty: no card
    /// modes, so every heir's kit is open, as in the other kit vectors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heir_cards: Vec<String>,
}

/// The set id the kit vectors print (a placeholder: the kits depend on the
/// card only through its seats and its bundle list).
pub const KIT_SET_ID: &str = "5e7a1d0c0ffee000";
/// The card digest the kit vectors print.
pub const KIT_DIGEST: &str = "9c41aa00bb11cc22";

fn letter_of_text(s: &str) -> Result<u8, Error> {
    match s.as_bytes() {
        [c @ b'A'..=b'P'] => Ok(c - b'A'),
        _ => Err(Error::Manifest(format!("kit case: letter {s}"))),
    }
}

/// Parses a bundle entry as [`crate::kits::entry_text`] prints it.
pub fn parse_entry(s: &str) -> Result<crate::header::BundleEntry, Error> {
    use crate::header::{AccountSeed, BundleEntry, Child, ChildLength, Purpose};
    let bad = || Error::Manifest(format!("kit case: bundle entry {s}"));
    let parts: Vec<&str> = s.split(':').collect();
    let [who, purpose, account] = parts[..] else {
        return Err(bad());
    };
    let purpose = match purpose {
        "44" => Purpose::Bip44,
        "49" => Purpose::Bip49,
        "84" => Purpose::Bip84,
        "86" => Purpose::Bip86,
        _ => return Err(bad()),
    };
    let account: u32 = account.parse().map_err(|_| bad())?;
    let seed = if who == "held" {
        AccountSeed::Held
    } else {
        let w: Vec<&str> = who.split('/').collect();
        match w[..] {
            [l] => AccountSeed::Letter {
                letter: letter_of_text(l)?,
                child: None,
            },
            [l, len, i] => AccountSeed::Letter {
                letter: letter_of_text(l)?,
                child: Some(Child {
                    length: match len {
                        "12" => ChildLength::Words12,
                        "24" => ChildLength::Words24,
                        _ => return Err(bad()),
                    },
                    index: i.parse().map_err(|_| bad())?,
                    // The child's letter is the hot seat's; the kits read it
                    // from the case's hot child.
                    child_letter: 0,
                }),
            },
            _ => return Err(bad()),
        }
    };
    Ok(BundleEntry::Account {
        seed,
        purpose,
        account,
    })
}

impl KitCase {
    /// A `create` run at tip 900,000 with fingerprints, no key in the
    /// Pubkeys TLV and no hot child; `letters` as `"A,B,H"`.
    pub fn new(template: &str, letters: &str, roles: &[&str]) -> KitCase {
        KitCase {
            template: template.into(),
            rows: Vec::new(),
            letters: letters.split(',').map(str::to_owned).collect(),
            fingerprints: Vec::new(),
            keyed: Vec::new(),
            hot: None,
            bundle: Vec::new(),
            roles: roles.iter().map(|r| (*r).to_owned()).collect(),
            verb: "create".into(),
            tip_height: 900_000,
            card_fingerprints: true,
            set_id: KIT_SET_ID.into(),
            digest: KIT_DIGEST.into(),
            heir_holds_hot_path: false,
            tip_time: None,
            lead_seconds: None,
            delta_height: None,
            delta_time: None,
            first_hot_child: None,
            card_lengths: Vec::new(),
            heir_cards: Vec::new(),
        }
    }

    /// Adds a 24-word hot child of `parent` at `index`, of letter `child`,
    /// on `seat`; its cheap hot wallet `P/24/i:86:0` joins the bundle list.
    pub fn hot(mut self, seat: Option<u8>, parent: &str, index: u32, child: &str) -> KitCase {
        self.bundle.push(format!("{parent}/24/{index}:86:0"));
        self.hot = Some(KitHotSpec {
            seat,
            parent: parent.into(),
            index,
            child_letter: child.into(),
            parent_fingerprint: None,
            parent_passphrase: false,
        });
        self
    }

    /// Records `--first-hot-child <parent>` (the history input M10b makes
    /// mandatory).
    pub fn first_hot_child(mut self, parent: &str) -> KitCase {
        self.first_hot_child = Some(parent.into());
        self
    }

    /// The run's evaluator: a template `after()` gets a 52,560-block height
    /// delta (spec §4).
    pub fn evaluator(&self) -> Result<crate::eval::Evaluator, Error> {
        let t =
            crate::template::parse_template(&self.template, crate::template::Keys::Synthetic, T)?;
        let axis = if self.delta_height.is_some() || self.delta_time.is_some() {
            crate::eval::EpochAxis {
                delta_height: self.delta_height,
                delta_time: self.delta_time,
                ..crate::eval::EpochAxis::none()
            }
        } else if self.template.contains("after(") {
            crate::eval::EpochAxis {
                delta_height: Some(52_560),
                ..crate::eval::EpochAxis::none()
            }
        } else {
            crate::eval::EpochAxis::none()
        };
        let rows = self
            .rows
            .iter()
            .map(|r| r.parse())
            .collect::<Result<Vec<crate::eval::Row>, Error>>()?;
        crate::eval::Evaluator::new(&t.descriptor, axis, rows)
    }

    /// The run's context.
    pub fn ctx(&self) -> Result<crate::guard::Ctx, Error> {
        let mut c = hot_ctx();
        c.tip = crate::eval::Tip {
            height: self.tip_height,
            time: self
                .tip_time
                .unwrap_or(1_700_000_000 + (self.tip_height - 900_000) * 600),
        };
        if let Some(s) = self.lead_seconds {
            c.lead.seconds = s;
        }
        c.verb = match self.verb.as_str() {
            "create" => crate::guard::Verb::Create,
            "upgrade" => crate::guard::Verb::Upgrade,
            v => return Err(Error::Manifest(format!("kit case: verb {v}"))),
        };
        Ok(c)
    }

    /// The case's card, for `f`.
    pub fn with_card<R>(
        &self,
        f: impl FnOnce(&crate::kits::KitCard<'_>) -> Result<R, Error>,
    ) -> Result<R, Error> {
        let ev = self.evaluator()?;
        let letters = self
            .letters
            .iter()
            .map(|l| letter_of_text(l))
            .collect::<Result<Vec<u8>, Error>>()?;
        let mut card = crate::kits::KitCard::new(&ev, self.ctx()?, &letters, T);
        for (i, fp) in self.fingerprints.iter().enumerate() {
            if let (Some(seat), Some(fp)) = (card.seats.get_mut(i), fp) {
                seat.fingerprint = Some(
                    fp.parse()
                        .map_err(|_| Error::Manifest(format!("kit case: fingerprint {fp}")))?,
                );
            }
        }
        for &k in &self.keyed {
            if let Some(seat) = card.seats.get_mut(usize::from(k)) {
                seat.keyed = true;
            }
        }
        if let Some(h) = &self.hot {
            card.hot = Some(crate::kits::KitHot {
                seat: h.seat,
                parent: letter_of_text(&h.parent)?,
                length: crate::header::ChildLength::Words24,
                index: h.index,
                child_letter: letter_of_text(&h.child_letter)?,
                parent_fingerprint: match &h.parent_fingerprint {
                    Some(f) => Some(
                        f.parse()
                            .map_err(|_| Error::Manifest(format!("kit case: fingerprint {f}")))?,
                    ),
                    None => None,
                },
                parent_passphrase: h.parent_passphrase,
            });
        }
        card.bundle = self
            .bundle
            .iter()
            .map(|e| parse_entry(e))
            .collect::<Result<_, _>>()?;
        card.set_id = self.set_id.clone();
        card.digest = self.digest.clone();
        card.fingerprints = self.card_fingerprints;
        card.heir_holds_hot_path = self.heir_holds_hot_path;
        if !self.card_lengths.is_empty() {
            card.card_length = Some(crate::kits::card_length_words_of(&self.card_lengths));
        }
        if !self.heir_cards.is_empty() {
            card.heir_modes = Some(crate::kits::heir_card_modes(
                &self.heir_cards,
                &self.role_decls()?,
            )?);
        }
        f(&card)
    }

    /// The parsed `--role` values.
    pub fn role_decls(&self) -> Result<Vec<crate::kits::RoleDecl>, Error> {
        self.roles
            .iter()
            .map(|r| crate::kits::parse_role(r))
            .collect()
    }

    /// Builds the kits.
    pub fn run(&self) -> Result<crate::kits::Kits, Error> {
        let roles = self.role_decls()?;
        self.with_card(|card| crate::kits::build_kits(card, &roles))
    }

    /// The case as JSON.
    pub fn json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    /// The case from JSON.
    pub fn from_json(j: &Value) -> Result<KitCase, Error> {
        serde_json::from_value(j.clone()).map_err(|e| Error::Manifest(format!("kit case: {e}")))
    }

    /// The run's outcome as JSON: every kit, the extra plates, the prints
    /// and the warnings; or the refusal.
    pub fn outcome(&self) -> Value {
        match self.run() {
            Ok(k) => kits_json(&k),
            Err(e) => json!({ "refusal": e.to_string() }),
        }
    }
}

/// Kits as JSON.
pub fn kits_json(k: &crate::kits::Kits) -> Value {
    use crate::kits::Place;
    json!({
        "kits": k.kits.iter().map(|kit| json!({
            "name": kit.name,
            "role": kit.role.token(),
            "ms1": kit.ms1.iter().map(|p| p.name()).collect::<Vec<_>>(),
            "mk1": kit.mk1,
            "notes": kit.notes,
        })).collect::<Vec<_>>(),
        "extras": k.extras.iter().map(|x| json!({
            "seat": x.seat,
            "seed": x.seed.to_string(),
            "place": match x.place {
                Place::WithSeed(m) => m.to_string(),
                Place::OwnPlace => "own".to_owned(),
                Place::ExtrasPlace => "extras".to_owned(),
            },
        })).collect::<Vec<_>>(),
        "total": k.total_line(),
        "prints": k.prints,
        "warnings": k.warnings,
    })
}

fn kit_vector(
    name: &'static str,
    rows: Vec<&'static str>,
    cases: Vec<(&str, KitCase)>,
) -> M10aVector {
    let cases: Vec<Value> = cases
        .into_iter()
        .map(|(label, c)| {
            json!({
                "label": label,
                "case": c.json(),
                "outcome": c.outcome(),
            })
        })
        .collect();
    M10aVector {
        name,
        trace_rows: rows.clone(),
        body: json!({
            "name": name,
            "trace_rows": rows,
            "kind": "kits",
            "cases": cases,
        }),
    }
}

fn kit_refusal(name: &'static str, row: &'static str, case: KitCase) -> Result<M10aVector, Error> {
    let text = err_text(case.run())?;
    Ok(refusal(name, row, "kits", case.json(), text))
}

/// A 2-of-3 over seats A, B, H.
pub const KIT3: &str = "wsh(multi(2,@0,@1,@2))";
/// The spec's owner-heir template.
pub const KIT_OWNER_HEIR: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
/// Spec §5c r21 I3's binary tap tree.
pub const KIT_R21I3: &str =
    "tr(UNSPENDABLE(liana),{pk(@0),{pk(@1),and_v(v:pk(@2),after(1260000))}})";
/// Spec §5c r22 I2's refusal template.
pub const KIT_R22I2: &str = "tr(UNSPENDABLE(liana),{pk(@0),{thresh(2,pk(@1),s:pk(@2),s:pk(@3)),and_v(v:pk(@4),after(1260000))}})";
/// Spec §5c L4341's co-signer template.
pub const KIT_OR_D_THRESH: &str = "wsh(or_d(pk(@0),thresh(2,pk(@1),s:pk(@2))))";
/// Spec §5c L3813's hot-branch template (r41 I-1).
pub const KIT_AFTER1300000: &str = "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})";
/// Spec §7 `create` L6294's `or_i` template (r39 M-3, r40 I-1).
pub const KIT_OR_I_5000: &str =
    "wsh(or_i(and_v(v:pk(@0),older(5000)),and_v(v:pkh(@1),after(1260000))))";

fn with_flag(mut c: KitCase) -> KitCase {
    c.heir_holds_hot_path = true;
    c
}

/// Spec §5c L3732's heir path at tip time 1,787,000,000 (r36 N-6):
/// `and_v(v:pk(@1),and_v(v:after(1700000000),older(<older>)))` beside the
/// owner's `pk(@0)`. As in [`hotcold_time_case`], a zero lead in seconds
/// and a time delta of 87,000,000 s put the anchored time lock at the tip at
/// the first receivable epoch (1).
pub fn heir_time_case(older: u32) -> KitCase {
    let mut c = KitCase::new(
        &format!("wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1700000000),older({older})))))"),
        "A,H",
        &["alice=creator:A,H", "bob=heir:H"],
    );
    c.tip_time = Some(1_787_000_000);
    c.lead_seconds = Some(0);
    c.delta_time = Some(87_000_000);
    c
}

/// Stage D: kits by role, the extra plates, the hot-child parent and the
/// no-cold-owner-key warning.
fn kit_vectors() -> Result<Vec<M10aVector>, Error> {
    let mut out = Vec::new();
    // Spec §5c L3297: the three role sets; the card is the same in all.
    out.push(kit_vector(
        "m10a_kit_vec_roles_basic",
        vec!["m10a_kit_vec_roles_basic"],
        vec![
            (
                "alice=creator:A,B bob=heir:H",
                KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B", "bob=heir:H"]),
            ),
            (
                "alice=creator:A,B,H bob=heir:H",
                KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B,H", "bob=heir:H"]),
            ),
            (
                "alice=creator:A,B,H carol=helper",
                KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B,H", "carol=helper"]),
            ),
        ],
    ));
    // Spec §3 *Card length*, test vectors (FOLLOWUPS
    // `mr-card-length-in-codec-vectors`): the same template, letters and
    // roles as above (plus a helper), each string's length an input, in
    // three cases. Cases 1 and 2 give no card modes, so bob's kit is open;
    // case 3 gives no `mk encode` lines, so the creator's executor-only-plate
    // lines (§5c) are absent.
    {
        let roles = ["alice=creator:A,B", "bob=heir:H", "carol=helper"];
        let case = |lens: Vec<usize>, heir_cards: &[&str]| {
            let mut c = KitCase::new(KIT3, "A,B,H", &roles);
            c.card_lengths = lens;
            c.heir_cards = heir_cards.iter().map(|h| (*h).to_owned()).collect();
            c
        };
        let chunked: Vec<usize> = std::iter::repeat_n(96, 60).chain([43]).collect();
        out.push(kit_vector(
            "m10a_kit_vec_card_length",
            vec!["m10a_kit_vec_card_length"],
            vec![
                ("one string of 96 characters", case(vec![96], &[])),
                ("61 chunks: 60 of 96 and 1 of 43", case(chunked, &[])),
                (
                    "one string of 96 characters, bob=executor:carol",
                    case(vec![96], &["bob=executor:carol"]),
                ),
            ],
        ));
    }
    out.push(kit_vector(
        "m10a_c1_vec_creator_ABH",
        vec!["m10a_c1_vec_creator_ABH"],
        vec![(
            "alice=creator:A,B,H bob=heir:H",
            KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B,H", "bob=heir:H"]),
        )],
    ));
    // Spec §5c L3304: creator only, and the recovery with seat @2's extra
    // plate after losing ms1 C.
    let mut v = kit_vector(
        "m10a_c1_vec_creator_only_2of3",
        vec!["m10a_c1_vec_creator_only_2of3"],
        vec![(
            "alice=creator:A,B,C",
            KitCase::new(KIT3, "A,B,C", &["alice=creator:A,B,C"]),
        )],
    );
    let mut rec = SeatCase::new(
        KIT3,
        vec![
            SeedSpec::tag(0, "a"),
            SeedSpec::tag(1, "b"),
            SeedSpec::tag(2, "c"),
        ],
        crate::plates::SeatVerb::Export,
    );
    rec.seeds = vec![SeedSpec::tag(0, "a"), SeedSpec::tag(1, "b")];
    rec.keys = vec![KeySpec::plate(2)];
    let seated = rec.run()?;
    v.body["recovery"] = json!({
        "label": "export --seeds A,B --keys <seat @2's extra plate>",
        "case": rec.json(),
        "fillers": seated.seats.iter().map(|f| f.as_ref().map(|f| f.filler.text()).unwrap_or("-".into())).collect::<Vec<_>>(),
        "missing": seated.missing(),
    });
    out.push(v);
    // RB stage D (spec §5c L4805, r44 M-2): with `--same-seed`,
    // `multi(2,@0,@1,@2)` with @0 and @1 of seed A does not survive A's loss
    // (library level, a given `Ctx`).
    {
        let name = "m10a_c1_vec_same_seed_multi2_not_survivable";
        let case = KitCase::new(KIT3, "A,A,B", &["alice=creator:A,B"]);
        let kits = case.run()?;
        let mut losses = Vec::new();
        for (letter, text) in [(0u8, "A"), (1, "B")] {
            let survivable = case.with_card(|card| {
                kits.survivable(card, "alice", crate::kits::SeedRef::letter(letter))
            })?;
            losses.push(json!({ "kit": "alice", "seed": text, "survivable": survivable }));
        }
        out.push(M10aVector {
            name,
            trace_rows: vec![name],
            body: json!({
                "name": name,
                "trace_rows": [name],
                "kind": "c1_survivable",
                "label": "--same-seed, alice=creator:A,B",
                "case": case.json(),
                "outcome": case.outcome(),
                "losses": losses,
            }),
        });
    }
    // Spec §5c L3187 (r32 I-1): keyed for @0 only.
    let mut partial = KitCase::new(KIT3, "A,B,C", &["alice=creator:A,B,C"]);
    partial.keyed = vec![0];
    partial.verb = "upgrade".into();
    out.push(kit_vector(
        "m10a_c1_vec_partial_keyed",
        vec!["m10a_c1_vec_partial_keyed"],
        vec![("upgrade, keyed @0, alice=creator:A,B,C", partial)],
    ));
    // Spec §5c L3291: heir lists the hot child's parent.
    out.push(kit_vector(
        "m10a_kit_vec_heir_lists_hot_parent_refused",
        vec!["m10a_kit_vec_heir_lists_hot_parent_refused"],
        vec![(
            "--hot @0 --hot-child H:24, alice=creator:A,B,C,H bob=heir:H",
            KitCase::new(
                KIT_R22I2,
                "K,A,B,C,H",
                &["alice=creator:A,B,C,H", "bob=heir:H"],
            )
            .hot(Some(0), "H", 0, "K")
            .first_hot_child("H"),
        )],
    ));
    // Spec §5c L3236 (r21 I3).
    let r21 = |roles: &[&str]| KitCase::new(KIT_R21I3, "A,K,H", roles).hot(Some(1), "A", 0, "K");
    // The vector's `create` form carries `--first-hot-child A` (M10b).
    let r21v = |roles: &[&str]| r21(roles).first_hot_child("A");
    out.push(kit_vector(
        "m10a_kit_vec_r21i3_hot_kit",
        vec!["m10a_kit_vec_r21i3_hot_kit"],
        vec![
            ("bob=heir:H", r21v(&["alice=creator:A", "bob=heir:H"])),
            ("bob=heir:H,A", r21v(&["alice=creator:A", "bob=heir:H,A"])),
            (
                "bob=heir:H,hot",
                r21v(&["alice=creator:A", "bob=heir:H,hot"]),
            ),
            (
                "bob=heir:H,hot --heir-holds-hot-path",
                with_flag(r21v(&["alice=creator:A", "bob=heir:H,hot"])),
            ),
        ],
    ));
    // RA stage D: the heir test at 660 s (spec §5c L3732, r35 M-7).
    out.push(kit_vector(
        "m10a_kit_vec_heir_older2400_passes",
        vec!["m10a_kit_vec_heir_older2400_passes"],
        vec![("older(2400) at tip time 1787000000", heir_time_case(2400))],
    ));
    out.push(kit_vector(
        "m10a_kit_vec_heir_older2000_refused",
        vec!["m10a_kit_vec_heir_older2000_refused"],
        vec![("older(2000) at tip time 1787000000", heir_time_case(2000))],
    ));
    // Spec §5c L3813 (r41 I-1, r42 M-5).
    let after13 = |roles: &[&str]| {
        let mut c = KitCase::new(KIT_AFTER1300000, "A,K,H", roles).hot(Some(1), "A", 0, "K");
        c.tip_height = 1_250_000;
        c.delta_height = Some(65_536);
        c
    };
    out.push(kit_vector(
        "m10a_kit_vec_hot_branch_after1300000",
        vec!["m10a_kit_vec_hot_branch_after1300000"],
        vec![
            (
                "bob=heir:H,hot",
                after13(&["alice=creator:A", "bob=heir:H,hot"]),
            ),
            (
                "bob=heir:H,hot --heir-holds-hot-path",
                with_flag(after13(&["alice=creator:A", "bob=heir:H,hot"])),
            ),
        ],
    ));
    // Spec §5c L5156 and §7 `create` L6294: `hot` with H holds every seat.
    for (name, card) in [
        (
            "m10a_kit_vec_owner_heir_hot_every_seat",
            KitCase::new(KIT_OWNER_HEIR, "K,H", &[]).hot(Some(0), "A", 0, "K"),
        ),
        (
            "m10a_kit_vec_or_i_older5000",
            KitCase::new(KIT_OR_I_5000, "K,H", &[]).hot(Some(0), "A", 0, "K"),
        ),
    ] {
        let roles = |r: &[&str]| {
            let mut c = card.clone();
            c.roles = r.iter().map(|x| (*x).to_owned()).collect();
            c
        };
        out.push(kit_vector(
            name,
            vec![name],
            vec![
                ("bob=heir:H", roles(&["alice=creator:A", "bob=heir:H"])),
                (
                    "bob=heir:H,hot",
                    roles(&["alice=creator:A", "bob=heir:H,hot"]),
                ),
                (
                    "bob=heir:H,hot --heir-holds-hot-path",
                    with_flag(roles(&["alice=creator:A", "bob=heir:H,hot"])),
                ),
            ],
        ));
    }
    // Spec §5c L4341 (r27 M-1, r28 M-3).
    out.push(kit_vector(
        "m10a_hot_vec_no_cold_owner_key",
        vec!["m10a_hot_vec_no_cold_owner_key"],
        vec![
            (
                "owner-heir --hot @0 --hot-child A:24, alice=creator:A,H bob=heir:H",
                KitCase::new(KIT_OWNER_HEIR, "K,H", &["alice=creator:A,H", "bob=heir:H"])
                    .hot(Some(0), "A", 1, "K")
                    .first_hot_child("A"),
            ),
            (
                "or_d/thresh --hot @1, alice=creator:A carol=cosigner:C",
                KitCase::new(
                    KIT_OR_D_THRESH,
                    "A,K,C",
                    &["alice=creator:A", "carol=cosigner:C"],
                )
                .hot(Some(1), "A", 0, "K")
                .first_hot_child("A"),
            ),
            (
                "or_d/thresh --hot @0, alice=creator:A,B carol=cosigner:C",
                KitCase::new(
                    KIT_OR_D_THRESH,
                    "K,B,C",
                    &["alice=creator:A,B", "carol=cosigner:C"],
                )
                .hot(Some(0), "A", 0, "K")
                .first_hot_child("A"),
            ),
        ],
    ));
    // Spec §5c L4303 (r22 M3, r23 N2): the parent's own letter is skipped.
    {
        let parent = SeedSpec::tag(0, "A214").seed()?;
        let h = SeedSpec::tag(7, "h").seed()?;
        let taken = BTreeSet::from([h.letter()]);
        let (i, child) = crate::hot::hot_child_search(
            &parent,
            crate::header::ChildLength::Words24,
            &taken,
            &crate::hot::HotHistory::none(),
        )?;
        let entry = crate::kits::entry_text(&crate::hot::hot_entry(parent.letter(), &child)?);
        let map = vec![letter_text(child.letter()), letter_text(h.letter())];
        let mut refused = KitCase::new(
            KIT_OWNER_HEIR,
            &map.join(","),
            &["alice=creator:H", "bob=heir:H"],
        )
        .hot(Some(0), "A", i, &letter_text(child.letter()));
        refused.roles = vec!["alice=creator:H".into()];
        let accepted = KitCase::new(
            KIT_OWNER_HEIR,
            &map.join(","),
            &["alice=creator:A", "bob=heir:H"],
        )
        .hot(Some(0), "A", i, &letter_text(child.letter()));
        let mut v = kit_vector(
            "m10a_hot_vec_parent_own_letter",
            vec!["m10a_hot_vec_parent_own_letter"],
            vec![
                ("alice=creator:A bob=heir:H", accepted),
                ("alice=creator:H", refused),
            ],
        );
        v.body["search"] = json!({
            "parent": "A/A214",
            "seeds": ["A/A214", "H/h"],
            "child_0_letter": letter_text(parent.bip85_child(crate::header::ChildLength::Words24, 0)?.letter()),
            "index": i,
            "seat_map": map,
            "entry": entry,
        });
        out.push(v);
    }

    // Every kits refusal kind.
    let t3 = |roles: &[&str]| KitCase::new(KIT3, "A,B,H", roles);
    let mut shared = KitCase::new(KIT3, "A,C,C", &["alice=creator:A,C"]);
    shared.fingerprints = vec![
        Some("aa000001".into()),
        Some("cc000001".into()),
        Some("cc000002".into()),
    ];
    shared.verb = "upgrade".into();
    let mut shared_unlisted = shared.clone();
    shared_unlisted.roles = vec!["alice=creator:A,C#cc000001".into()];
    for (name, row, case) in [
        (
            "m10a_refuse_role_grammar",
            "m10a_kit_role_grammar",
            t3(&["alice=owner:A,B,H"]),
        ),
        (
            "m10a_refuse_role_duplicate",
            "m10a_kit_role_grammar",
            t3(&["alice=creator:A,B,H", "alice=heir:H"]),
        ),
        (
            "m10a_refuse_role_letters_mandatory",
            "m10a_kit_creator_letters_mandatory",
            t3(&["alice=creator"]),
        ),
        (
            "m10a_refuse_cosigner_letters_mandatory",
            "m10a_kit_cosigner_letters_mandatory",
            t3(&["alice=creator:A,B,H", "carol=cosigner"]),
        ),
        (
            "m10a_refuse_helper_letters",
            "m10a_kit_helper_all_mk1",
            t3(&["alice=creator:A,B,H", "carol=helper:A"]),
        ),
        (
            "m10a_refuse_role_child_letter",
            "m10a_kit_child_letter_refused",
            r21(&["alice=creator:A", "bob=heir:H,K"]),
        ),
        (
            "m10a_refuse_role_shared_letter_bare",
            "m10a_kit_shared_letter_needs_fp",
            shared,
        ),
        (
            "m10a_refuse_listed_letter_unused",
            "m10a_kit_listed_letter_unused_refused",
            t3(&["alice=creator:A,B,H,D"]),
        ),
        (
            "m10a_refuse_listed_fingerprint_no_seat",
            "fj1_kits_fp_spelling_bundle_letter_fp_refused",
            {
                let mut k = t3(&["alice=creator:A,B,H,D#deadbeef"]);
                k.bundle.push("D:84:0".into());
                k
            },
        ),
        (
            "m10a_refuse_seat_unlisted",
            "m10a_kit_seat_unlisted_refused",
            t3(&["alice=creator:A,B"]),
        ),
        (
            "m10a_refuse_seat_unlisted_shared",
            "m10a_kit_seat_unlisted_refused",
            shared_unlisted,
        ),
        (
            "m10a_refuse_hot_parent_unlisted",
            "m10a_kit_hot_parent_unlisted_refused",
            KitCase::new(KIT_OWNER_HEIR, "K,H", &["alice=creator:H", "bob=heir:H"]).hot(
                Some(0),
                "A",
                1,
                "K",
            ),
        ),
        (
            "m10a_refuse_no_creator",
            "m10a_kit_no_creator_refused",
            t3(&["bob=heir:A,B,H"]),
        ),
        (
            "m10a_refuse_heir_every_seat",
            "m10a_kit_heir_every_seat_refused",
            t3(&["alice=creator:A,B,H", "bob=heir:A,B,H"]),
        ),
        (
            "m10a_refuse_heir_spends_today",
            "m10a_kit_heir_spends_today_refused",
            KitCase::new(
                "wsh(or_d(pk(@0),pk(@1)))",
                "A,H",
                &["alice=creator:A,H", "bob=heir:H"],
            ),
        ),
        (
            // Two disjoint minimal sets, {@0} and {@1}: the removal order
            // (ascending seats) names @1 (RB review M-4).
            "m10a_refuse_heir_spends_today_minimal_set",
            "m10a_kit_spends_today_minimal_set_order",
            KitCase::new(
                "wsh(or_d(pk(@0),or_d(pk(@1),pk(@2))))",
                "A,B,H",
                &["alice=creator:A,B,H", "bob=heir:A,B"],
            ),
        ),
        (
            "m10a_refuse_hot_parent_heir",
            "m10a_hot_parent_heir_listed_refused_reason",
            KitCase::new(
                KIT_R22I2,
                "K,A,B,C,H",
                &["alice=creator:A,B,C,H", "bob=heir:H"],
            )
            .hot(Some(0), "H", 0, "K"),
        ),
        (
            "m10a_refuse_hot_parent_heir_no_hot_seat",
            "m10a_hot_parent_heir_listed_refused_reason",
            KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B,H", "bob=heir:H"])
                .hot(None, "H", 0, "K"),
        ),
    ] {
        out.push(kit_refusal(name, row, case)?);
    }
    Ok(out)
}

/// The provisional layout questions vector `v` depends on (plan §4): none
/// since Q35's closing (spec PR 35: the card's purpose number, and every
/// key derived at the convention's paths, are normative), as for Q1's.
pub fn provisional(_v: &M10aVector) -> Vec<crate::layout::Question> {
    Vec::new()
}

/// The M10a family, in generation order.
pub fn vectors() -> Result<Vec<M10aVector>, Error> {
    let mut out = seeds_vectors()?;
    out.extend(hot_vectors()?);
    out.extend(seating_vectors()?);
    out.extend(kit_vectors()?);
    let mut names = BTreeSet::new();
    for v in &out {
        if !names.insert(v.name) {
            return Err(Error::Manifest(format!("vector {} appears twice", v.name)));
        }
    }
    out.shrink_to_fit();
    Ok(out)
}
