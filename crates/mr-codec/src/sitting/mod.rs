//! The files `mr-sitting` writes and `mr` reads (`design/SPEC_mr_sitting.md`
//! §2.2): the line rules of §4.1 ([`text`]), I1 the plan ([`plan`]), I2 the
//! hand-back ([`handback`]), I3 the plate payload ([`payload`]), I8 and I9
//! the closing files ([`closing`]), and the verify code ([`verify_code`]).
//! [`kit_files`] holds the two public files of a kit sitting
//! (`refugium-coordinator`'s kits slice 1).

pub mod blob;
pub mod closing;
pub mod handback;
pub mod kit_files;
pub mod payload;
pub mod plan;
pub mod sealed;
pub mod text;

/// A refusal of a sitting file: the 1-based line number and the reason text
/// of the spec's §15 (the ST-FILE rows). Its `Display` is the reason only;
/// the caller adds its own prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileError {
    /// The 1-based line the reason names.
    pub line: usize,
    /// The reason text (ST-FILE-01 … ST-FILE-10 after `line <n>: `).
    pub reason: String,
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.reason)
    }
}

impl std::error::Error for FileError {}

/// The verify code of spec §12.4: `upper(hex(SHA-256("refugium-verify 1\n" ‖
/// plan_sha256 ‖ "\n" ‖ block_id ‖ "\n" ‖ fp_field ‖ "\n"))[0..8])`, printed
/// `XXXX-XXXX`.
pub fn verify_code(plan_sha256: &str, block_id: &str, fp_field: &str) -> String {
    use bitcoin::hashes::{Hash, sha256};
    let text = format!("refugium-verify 1\n{plan_sha256}\n{block_id}\n{fp_field}\n");
    let h = sha256::Hash::hash(text.as_bytes()).to_byte_array();
    format!("{:02X}{:02X}-{:02X}{:02X}", h[0], h[1], h[2], h[3])
}
