//! The `mr1` checksum (spec §3 "String layer and checksum"; plan D3).
//!
//! BIP 93's regular codex32 code, BCH(93,80,8), run exactly as md1 and mk1
//! run it: md-codec's generator [`GEN_REGULAR`](md_codec::bch::GEN_REGULAR)
//! (BIP 93's `ms32_polymod` generator, term for term) from polymod init
//! `0x23181b3` (BIP 93's `ms32_polymod` init), over
//! `hrp_expand("mr") ‖ data ‖ checksum`, where `hrp_expand` is BIP 173's
//! `[c >> 5] ‖ 0 ‖ [c & 31]`. Domain separation from md1 and mk1 lies wholly in
//! the target residue [`MR_REGULAR_CONST`].
//!
//! **Length accounting: mr counts the 93-symbol period over the symbols
//! after `mr1`, as md1 does, not over current BIP 93's expanded length.**
//! Current BIP 93 picks the regular code when "the BIP-0173 expansion of the
//! human-readable part followed by the complete data part" is at most 93
//! values; for a two-character HRP (5 expanded values) that is at most 88
//! symbols after the prefix. mr, following spec §3 ("over 93 symbols, 80 data
//! plus 13 checksum") and md1, accepts up to 93 symbols after `mr1` (80 data
//! plus 13 checksum) and refuses more before any checksum work
//! ([`crate::codex32::parse`]). A port that applies BIP 93's expanded rule
//! refuses valid `mr1` strings of 89-93 symbols (76-80 data symbols) and
//! does not interoperate. Why this is sound:
//!
//! - the HRP is never a correction target: [`crate::codex32::parse`] requires
//!   the literal `mr1` (either case) and refuses anything else before any BCH
//!   work, so errors can only sit at polynomial degrees `0..L`, `L ≤ 93`;
//! - β has order 93, so at those degrees the β^d are distinct, and the 8
//!   consecutive roots β^77..β^84 give distance at least 9 over the data
//!   positions: t = 4 correction and 8-error detection hold;
//! - the HRP's symbols (degrees `L..L+5`, which alias low degrees mod 93 once
//!   `L > 88`) contribute a fixed constant that cancels in the residue and
//!   never carries an error.
//!
//! The exhaustive single-error sweep at L = 93 and the full two-error sweep
//! (`m2_bch_exhaustive_sweep.rs`) confirm this. Relatedly, BIP 93's init
//! `0x23181b3` is exactly the polymod state after feeding `hrp_expand("ms")`
//! from 1, so mr (like md1 and mk1) in effect feeds a constant 10-value prefix
//! (`"ms"` then `"mr"`); this is harmless and the spec pins it. The Go port
//! must follow this module, not BIP 93's length rule (FOLLOWUPS
//! `mr-bip93-length-accounting-go-port`).
//!
//! md-codec's own `bch_create_checksum_regular` / `bch_verify_regular` XOR
//! md1's residue and cannot be reused (spec §3); this module is mr's thin
//! wrapper over md-codec's public `polymod_run` and `hrp_expand`.

use md_codec::bch::{hrp_expand, polymod_run};

/// The human-readable part (spec §3: "**Prefix `mr`** (strings `mr1…`)").
pub const HRP: &str = "mr";

/// The domain string `MR_REGULAR_CONST` is derived from (spec §3: "the top 65
/// bits of `SHA-256("shibbolethnumsrefugium")`").
pub const RESIDUE_DOMAIN: &str = "shibbolethnumsrefugium";

/// mr1's target residue (spec §3: "**`0x085d21404aee15059`**"), the top 65
/// bits of `SHA-256(`[`RESIDUE_DOMAIN`]`)`; pinned by a drift test.
pub const MR_REGULAR_CONST: u128 = 0x085d21404aee15059;

/// Checksum length in symbols (spec §3: "then a 13-symbol checksum").
pub const CHECKSUM_SYMBOLS: usize = 13;

/// Data symbols one string carries at most (spec §3: "at most 80 data
/// symbols").
pub const DATA_SYMBOLS_MAX: usize = 80;

/// Symbols after `mr1` at most: 80 data plus 13 checksum (spec §3).
pub const CODEWORD_SYMBOLS_MAX: usize = DATA_SYMBOLS_MAX + CHECKSUM_SYMBOLS;

/// The md1/mk1/mr1 residue rule: the top 65 bits of `SHA-256(domain)`, read
/// big-endian (spec §3: "derived by md1's and mk1's rule").
pub fn residue_from_domain(domain: &str) -> u128 {
    use bitcoin::hashes::{Hash, sha256};
    let digest = sha256::Hash::hash(domain.as_bytes());
    let mut hi = [0u8; 16];
    hi.copy_from_slice(&digest.as_byte_array()[..16]);
    // The leading 128 bits, big-endian, shifted down to their top 65.
    u128::from_be_bytes(hi) >> (128 - 65)
}

/// `polymod(hrp_expand("mr") ‖ symbols)` from BIP 93's init. For a valid
/// string's symbols after `mr1` this equals [`MR_REGULAR_CONST`].
pub fn polymod(symbols: &[u8]) -> u128 {
    let mut input = hrp_expand(HRP);
    input.extend_from_slice(symbols);
    polymod_run(&input)
}

/// The 13 checksum symbols of `data` (spec §3: "the 13 symbols of
/// `polymod(hrp_expand("mr") ‖ data ‖ [0; 13]) ⊕ MR_REGULAR_CONST`, most
/// significant first").
pub fn create_checksum(data: &[u8]) -> [u8; CHECKSUM_SYMBOLS] {
    let mut word = data.to_vec();
    word.extend([0u8; CHECKSUM_SYMBOLS]);
    let p = polymod(&word) ^ MR_REGULAR_CONST;
    let mut out = [0u8; CHECKSUM_SYMBOLS];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = ((p >> (5 * (CHECKSUM_SYMBOLS - 1 - i))) & 0x1f) as u8;
    }
    out
}

/// Whether `data_with_checksum` (every symbol after `mr1`) is a valid
/// codeword (spec §3: "a string is valid iff `polymod(hrp_expand("mr") ‖
/// data ‖ checksum) = MR_REGULAR_CONST`"). False below 13 symbols. Length is
/// otherwise not checked here: [`crate::codex32::unwrap`] refuses a data part
/// over 93 symbols before it calls this.
pub fn verify(data_with_checksum: &[u8]) -> bool {
    data_with_checksum.len() >= CHECKSUM_SYMBOLS && polymod(data_with_checksum) == MR_REGULAR_CONST
}
