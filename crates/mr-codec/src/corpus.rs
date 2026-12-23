//! The test-vector corpus manifest (plan §4) and its provisional gate.
//!
//! The corpus lives in `crates/mr-codec/tests/vectors/`: one file family per
//! vector plus `manifest.json`, which traces each vector to TRACE rows and
//! tags it with every open question it depends on (plan D6). It is generated
//! by the hidden `mr vectors --out DIR` (plan D12); the drift gate regenerates
//! it and compares it with the committed tree.

use crate::Error;
use crate::layout::Question;
use serde::{Deserialize, Serialize};

/// The manifest's file name inside the corpus directory.
pub const MANIFEST_FILE: &str = "manifest.json";

/// The manifest format this release writes.
pub const MANIFEST_FORMAT: &str = "mr-vectors/1";

/// One vector of the corpus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VectorEntry {
    /// The vector's file-family name (`<name>.card.txt`, `<name>.json`).
    pub name: String,
    /// The TRACE rows the vector pins (at least one).
    pub trace_rows: Vec<String>,
    /// The open questions its bytes, text or behaviour depend on.
    pub provisional: Vec<Question>,
}

/// The corpus manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Always [`MANIFEST_FORMAT`].
    pub format: String,
    /// Whether the corpus is declared final (the Go port's contract).
    #[serde(rename = "final")]
    pub is_final: bool,
    /// The vectors, in generation order.
    pub vectors: Vec<VectorEntry>,
}

impl Manifest {
    /// A non-final manifest with no vectors (what M1 generates).
    pub fn empty() -> Self {
        Manifest {
            format: MANIFEST_FORMAT.to_owned(),
            is_final: false,
            vectors: Vec::new(),
        }
    }

    /// The provisional gate: a manifest may be declared final only when no
    /// vector carries a `Q11` tag (plan §4; Q1 and Q35, closed, have no tag
    /// left).
    pub fn validate(&self) -> Result<(), Error> {
        if self.format != MANIFEST_FORMAT {
            return Err(Error::Manifest(format!(
                "unknown format \"{}\" (expected \"{MANIFEST_FORMAT}\")",
                self.format
            )));
        }
        let mut names = std::collections::BTreeSet::new();
        for v in &self.vectors {
            if v.name.is_empty() {
                return Err(Error::Manifest("a vector has no name".into()));
            }
            if !names.insert(v.name.as_str()) {
                return Err(Error::Manifest(format!("vector {} appears twice", v.name)));
            }
            if v.trace_rows.is_empty() {
                return Err(Error::Manifest(format!(
                    "vector {} traces to no TRACE row",
                    v.name
                )));
            }
        }
        if self.is_final {
            let blocking: Vec<String> = self
                .vectors
                .iter()
                .filter_map(|v| {
                    let tags: Vec<String> = v
                        .provisional
                        .iter()
                        .filter(|q| !q.allowed_in_final_corpus())
                        .map(Question::to_string)
                        .collect();
                    (!tags.is_empty()).then(|| format!("{} ({})", v.name, tags.join(", ")))
                })
                .collect();
            if !blocking.is_empty() {
                return Err(Error::CorpusStillProvisional(blocking.join("; ")));
            }
        }
        Ok(())
    }

    /// The whole gate over a corpus directory: parses its manifest and runs
    /// [`Manifest::validate`]. Returns the manifest. (The README notice of a
    /// final corpus with vectors on a placeholder `Pr` is retired with Q35,
    /// spec PR 35.)
    pub fn validate_dir(dir: &std::path::Path) -> Result<Manifest, Error> {
        let manifest = std::fs::read_to_string(dir.join(MANIFEST_FILE))
            .map_err(|e| Error::Manifest(format!("{}: {e}", dir.join(MANIFEST_FILE).display())))?;
        let manifest = Manifest::from_json(&manifest)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// The committed JSON form: pretty-printed, with a trailing newline, so
    /// regeneration is byte-stable.
    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("manifest serialises");
        s.push('\n');
        s
    }

    /// Parses the committed JSON form.
    pub fn from_json(s: &str) -> Result<Self, Error> {
        serde_json::from_str(s).map_err(|e| Error::Manifest(e.to_string()))
    }
}

/// One generated file of the corpus (flat: every file sits beside
/// [`MANIFEST_FILE`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusFile {
    /// The file's name inside the corpus directory.
    pub name: String,
    /// Its contents.
    pub contents: String,
}

/// Generates the whole corpus: the manifest and every vector file, in
/// generation order. `mr vectors --out DIR` writes exactly this (plan D12).
pub fn generate() -> Result<(Manifest, Vec<CorpusFile>), Error> {
    let mut manifest = Manifest::empty();
    let mut files = Vec::new();
    for (name, rows, input) in string_vectors() {
        files.push(CorpusFile {
            name: format!("{name}.card.txt"),
            contents: format!("{input}\n"),
        });
        files.push(CorpusFile {
            name: format!("{name}.json"),
            contents: string_vector_json(name, &rows, &input),
        });
        manifest.vectors.push(VectorEntry {
            name: name.to_owned(),
            trace_rows: rows.iter().map(|r| (*r).to_owned()).collect(),
            // Spec §3: the string-layer vectors are layout-independent.
            provisional: Vec::new(),
        });
    }
    // M3's families: the unit walk, the evaluator and D11's rendering.
    for vec in crate::corpus_m3::vectors() {
        let mut body = serde_json::to_string_pretty(&crate::corpus_m3::vector_json(&vec))
            .expect("vector serialises");
        body.push('\n');
        files.push(CorpusFile {
            name: format!("{}.json", vec.name),
            contents: body,
        });
        manifest.vectors.push(VectorEntry {
            name: vec.name.to_owned(),
            trace_rows: vec.trace_rows.iter().map(|r| (*r).to_owned()).collect(),
            provisional: crate::corpus_m3::provisional(&vec),
        });
    }
    // M3's seat-check vectors (RA stage C).
    for (name, rows, body) in crate::corpus_m3::seat_check_vectors() {
        let mut text = serde_json::to_string_pretty(&body).expect("vector serialises");
        text.push('\n');
        files.push(CorpusFile {
            name: format!("{name}.json"),
            contents: text,
        });
        manifest.vectors.push(VectorEntry {
            name: name.to_owned(),
            trace_rows: rows.iter().map(|r| (*r).to_owned()).collect(),
            provisional: Vec::new(),
        });
    }
    // M4's family: epoch headers.
    for vec in crate::corpus_m4::vectors() {
        let mut body = serde_json::to_string_pretty(&crate::corpus_m4::vector_json(&vec)?)
            .expect("vector serialises");
        body.push('\n');
        files.push(CorpusFile {
            name: format!("{}.json", vec.name),
            contents: body,
        });
        manifest.vectors.push(VectorEntry {
            name: vec.name.to_owned(),
            trace_rows: vec.trace_rows.iter().map(|r| (*r).to_owned()).collect(),
            provisional: crate::corpus_m4::provisional(&vec),
        });
    }
    // M5's family: rows and slot-table presets.
    for vec in crate::corpus_m5::vectors() {
        let mut body = serde_json::to_string_pretty(&crate::corpus_m5::vector_json(&vec)?)
            .expect("vector serialises");
        body.push('\n');
        files.push(CorpusFile {
            name: format!("{}.json", vec.name),
            contents: body,
        });
        manifest.vectors.push(VectorEntry {
            name: vec.name.to_owned(),
            trace_rows: vec.trace_rows.iter().map(|r| (*r).to_owned()).collect(),
            provisional: crate::corpus_m5::provisional(&vec),
        });
    }
    // M6's family: whole cards (the payload, P⁺ and the decode checklist).
    for vec in crate::corpus_m6::vectors() {
        let mut body = serde_json::to_string_pretty(&crate::corpus_m6::vector_json(&vec)?)
            .expect("vector serialises");
        body.push('\n');
        files.push(CorpusFile {
            name: format!("{}.json", vec.name),
            contents: body,
        });
        manifest.vectors.push(VectorEntry {
            name: vec.name.to_owned(),
            trace_rows: vec.trace_rows.iter().map(|r| (*r).to_owned()).collect(),
            provisional: crate::corpus_m6::provisional(&vec),
        });
    }
    // M7's family: identity (the set id and the card digest).
    for vec in crate::corpus_m7::vectors() {
        let mut body = serde_json::to_string_pretty(&crate::corpus_m7::vector_json(&vec)?)
            .expect("vector serialises");
        body.push('\n');
        files.push(CorpusFile {
            name: format!("{}.json", vec.name),
            contents: body,
        });
        manifest.vectors.push(VectorEntry {
            name: vec.name.to_owned(),
            trace_rows: vec.trace_rows.iter().map(|r| (*r).to_owned()).collect(),
            provisional: crate::corpus_m7::provisional(&vec),
        });
    }
    // M8's family: chunked cards.
    for vec in crate::corpus_m8::vectors() {
        let mut body = serde_json::to_string_pretty(&crate::corpus_m8::vector_json(&vec)?)
            .expect("vector serialises");
        body.push('\n');
        files.push(CorpusFile {
            name: format!("{}.json", vec.name),
            contents: body,
        });
        manifest.vectors.push(VectorEntry {
            name: vec.name.to_owned(),
            trace_rows: vec.trace_rows.iter().map(|r| (*r).to_owned()).collect(),
            provisional: crate::corpus_m8::provisional(&vec),
        });
    }
    // M9's family: guardrails, spending cost, e_hi.
    for vec in crate::corpus_m9::vectors()? {
        let mut body = serde_json::to_string_pretty(&vec.body).expect("vector serialises");
        body.push('\n');
        files.push(CorpusFile {
            name: format!("{}.json", vec.name),
            contents: body,
        });
        manifest.vectors.push(VectorEntry {
            name: vec.name.to_owned(),
            trace_rows: vec.trace_rows.iter().map(|r| (*r).to_owned()).collect(),
            // Guardrails read no provisional layout question.
            provisional: Vec::new(),
        });
    }
    // M10a's family: seeds, letters, BIP-85, the hot seat, seating, kits.
    for vec in crate::corpus_m10a::vectors()? {
        let mut body = serde_json::to_string_pretty(&vec.body).expect("vector serialises");
        body.push('\n');
        files.push(CorpusFile {
            name: format!("{}.json", vec.name),
            contents: body,
        });
        manifest.vectors.push(VectorEntry {
            name: vec.name.to_owned(),
            trace_rows: vec.trace_rows.iter().map(|r| (*r).to_owned()).collect(),
            provisional: crate::corpus_m10a::provisional(&vec),
        });
    }
    // M10b's family: the hot-child floor and history.
    for vec in crate::corpus_m10b::vectors()? {
        let mut body = serde_json::to_string_pretty(&vec.body).expect("vector serialises");
        body.push('\n');
        files.push(CorpusFile {
            name: format!("{}.json", vec.name),
            contents: body,
        });
        manifest.vectors.push(VectorEntry {
            name: vec.name.to_owned(),
            trace_rows: vec.trace_rows.iter().map(|r| (*r).to_owned()).collect(),
            // The history rules read no provisional layout question: the
            // vectors carry set names, letters and indexes, no card bytes and
            // no origin path.
            provisional: Vec::new(),
        });
    }
    manifest.validate()?;
    Ok((manifest, files))
}

/// M2's family: the string-layer vectors of spec §3 ("Layout-independent
/// vectors"), as (name, TRACE rows, input string).
fn string_vectors() -> Vec<(&'static str, Vec<&'static str>, String)> {
    // 81 zero data symbols with a checksum valid under mr1's residue, built
    // around the encoder's 80-symbol cap: refused for its length alone.
    let mut s81 = vec![0u8; 81];
    s81[0] = crate::layout::VERSION;
    let mut word = s81.clone();
    word.extend([0u8; crate::bch::CHECKSUM_SYMBOLS]);
    let p = crate::bch::polymod(&word) ^ crate::bch::MR_REGULAR_CONST;
    s81.extend((0..13).map(|i| ((p >> (5 * (12 - i))) & 0x1f) as u8));
    vec![
        (
            "m2_str_vec_valid16",
            vec!["m2_str_vec_valid16"],
            "mr1pqqqqqqqqqqqqqqqkp84zc4lkrsth".to_owned(),
        ),
        (
            "m2_str_vec_md_residue_mr",
            vec!["m2_str_vec_md_residue_mr"],
            "mr1pqqqqqqqqqqqqqqqkgy93kk4mxq7f".to_owned(),
        ),
        (
            "m2_str_vec_md_residue_md",
            vec!["m2_str_vec_md_residue_md"],
            "mr1pqqqqqqqqqqqqqqq857zc65e2wfrt".to_owned(),
        ),
        (
            "m2_repair_vec_pos2",
            vec!["m2_repair_vec_pos2"],
            "mr1pqpqqqqqqqqqqqqqkp84zc4lkrsth".to_owned(),
        ),
        (
            "m2_str_vec_mixed_case",
            vec!["m2_str_vec_mixed_case_81_symbols"],
            "mr1PQQQQQQQqqqqqqqqkp84zc4lkrsth".to_owned(),
        ),
        (
            "m2_str_vec_81_data_symbols",
            vec!["m2_str_vec_mixed_case_81_symbols"],
            crate::codex32::render(&s81, false),
        ),
    ]
}

/// A string-layer vector's JSON: what verifying reads and what `repair` does.
fn string_vector_json(name: &str, rows: &[&str], input: &str) -> String {
    use serde_json::json;
    let verify = match crate::codex32::unwrap(input) {
        Ok(data) => json!({ "ok": true, "data_symbols": data.len() }),
        Err(e) => json!({ "ok": false, "refusal": e.to_string() }),
    };
    let repair = match crate::repair::repair(&[input]) {
        // Errata E105: a result `mr repair` does not print is its refusal.
        Ok(r) if !r.prints(r.decodes(crate::Network::Main)) => json!({
            "exit": r.exit_code(crate::Network::Main),
            "refusal": crate::chunked::decode_strings(&r.strings, crate::Network::Main)
                .err()
                .map(|e| e.to_string()),
        }),
        Ok(r) => json!({
            "exit": r.exit_code(crate::Network::Main),
            "strings": r.strings,
            "corrections": r.corrections.iter().map(|c| json!({
                "string_index": c.string_index,
                "position": c.position,
                "was": c.was.to_string(),
                "now": c.now.to_string(),
            })).collect::<Vec<_>>(),
            "report": r.render_text(),
        }),
        Err(e) => json!({ "exit": crate::repair::EXIT_FAILED, "refusal": e.to_string() }),
    };
    let v = json!({
        "name": name,
        "trace_rows": rows,
        "input": input,
        "verify": verify,
        "repair": repair,
    });
    let mut s = serde_json::to_string_pretty(&v).expect("vector serialises");
    s.push('\n');
    s
}
