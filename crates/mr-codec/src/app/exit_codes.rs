//! The constellation's exit codes (mnemonic-engrave
//! `design/SPEC_constellation_exit_codes.md` §3, errata E105).
//!
//! Codes 1 to 63 are sums of six bits, each sum unique; [`USAGE`] and
//! [`INTERNAL`] never combine; [`STOPPED`] is the operator's stop (and
//! Ctrl-C), and a process killed by signal N is reported by the shell as
//! 128 + N.
//!
//! This is a copy of mnemonic-io-lib's `exit` constants, kept here for good:
//! mr-codec takes no CLI dependency (spec decision 4). The unit test below
//! pins every number to the spec's §3 table.

/// Everything requested was done and every check passed.
pub const OK: u8 = 0;
/// The input is well-formed, and a comparison against something else came
/// out no (a verify mismatch, a stub that is not this card's).
pub const NO: u8 = 1;
/// An input is wrong for this verb whatever the flags.
pub const INVALID: u8 = 2;
/// The tool checked part of the result and could not confirm it (a
/// correction with no oracle).
pub const UNVERIFIED: u8 = 4;
/// The tool declined under a safety or policy rule that a flag, network,
/// channel or destination would waive, or a network mismatch.
pub const REFUSED: u8 = 8;
/// A checksum correction was applied and the corrected value used.
pub const REPAIRED: u8 = 16;
/// Something the tool needed from the system failed or is missing (a file,
/// stdout, stdin, a device, a helper, a lock).
pub const IO: u8 = 32;
/// The command line alone is wrong; nothing ran. Never combines.
pub const USAGE: u8 = 64;
/// A bug (Rust's panic code, and any failure no class covers). Never
/// combines.
pub const INTERNAL: u8 = 101;
/// The operator stopped the run, at a prompt or with Ctrl-C (128 + SIGINT).
pub const STOPPED: u8 = 130;

/// The verb succeeded (an alias of [`OK`]).
pub const SUCCESS: u8 = OK;

/// A set of the six combinable bits (1 to 32).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bits(u8);

impl Bits {
    /// No bit: [`OK`].
    pub const EMPTY: Bits = Bits(0);

    /// The bits of `code`, when `code` is a sum of the six bits (0 … 63).
    pub fn from_code(code: u8) -> Option<Bits> {
        (code <= 63).then_some(Bits(code))
    }

    /// Whether every bit of `bit` is set.
    pub fn contains(self, bit: u8) -> bool {
        bit != 0 && self.0 & bit == bit
    }

    /// The exit status: the sum of the bits.
    pub fn to_exit_code(self) -> u8 {
        self.0
    }
}

impl std::ops::BitOr<u8> for Bits {
    type Output = Bits;
    fn bitor(self, bit: u8) -> Bits {
        debug_assert!(bit <= 63, "{bit} is not a combinable bit");
        Bits(self.0 | (bit & 63))
    }
}

impl std::ops::BitOr for Bits {
    type Output = Bits;
    fn bitor(self, o: Bits) -> Bits {
        Bits(self.0 | o.0)
    }
}

impl std::ops::BitOrAssign<u8> for Bits {
    fn bitor_assign(&mut self, bit: u8) {
        *self = *self | bit;
    }
}

/// Adds `bit` to an exit code: a sum of bits gains it; [`USAGE`],
/// [`INTERNAL`], [`STOPPED`] and a signal's code are kept as they are.
pub fn add(code: u8, bit: u8) -> u8 {
    match Bits::from_code(code) {
        Some(b) => (b | bit).to_exit_code(),
        None => code,
    }
}

/// The root `--help`'s closing legend (spec R11), word for word.
pub const LEGEND: &str = "Exit status: 0 = done, every check passed. 64 = bad command line, nothing ran. 101 = internal error. 130 = stopped by the operator. Other codes from 128 up = killed by a signal. Otherwise the sum (1 to 63) of: 1 a check said no; 2 an input is invalid; 4 verify the result before trusting it; 8 refused (network mismatch, secret on the command line, unsafe output); 16 a correction was applied; 32 a file, device or helper failed.";

#[cfg(test)]
mod tests {
    use super::*;

    /// E105: the numbers are the exit-code spec's §3 table.
    #[test]
    fn e105_exit_codes_pinned() {
        assert_eq!(
            (OK, NO, INVALID, UNVERIFIED, REFUSED, REPAIRED, IO),
            (0, 1, 2, 4, 8, 16, 32)
        );
        assert_eq!((USAGE, INTERNAL, STOPPED), (64, 101, 130));
        // Six bits: every sum is unique and below USAGE.
        let bits = [NO, INVALID, UNVERIFIED, REFUSED, REPAIRED, IO];
        assert_eq!(bits.iter().fold(0u8, |a, b| a | b), 63);
        let b = Bits::EMPTY | REPAIRED | UNVERIFIED;
        assert_eq!(b.to_exit_code(), 20);
        assert!(b.contains(REPAIRED) && b.contains(UNVERIFIED) && !b.contains(INVALID));
        assert_eq!(add(OK, IO), 32);
        assert_eq!(add(20, INVALID), 22);
        assert_eq!(add(USAGE, IO), USAGE);
        assert_eq!(add(INTERNAL, IO), INTERNAL);
        assert_eq!(Bits::from_code(64), None);
    }
}
