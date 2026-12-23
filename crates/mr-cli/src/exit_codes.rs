//! Exit codes (errata E105): the constellation's exit-code spec
//! (mnemonic-engrave `design/SPEC_constellation_exit_codes.md` §3), which
//! replaces plan D9. Every verb exits 0, a sum (1 … 63) of the six bits
//! `NO` 1, `INVALID` 2, `UNVERIFIED` 4, `REFUSED` 8, `REPAIRED` 16 and `IO`
//! 32, `USAGE` 64 or `INTERNAL` 101 (`mr-sitting` also `STOPPED` 130).
//! The numbers are `mr_codec::app::exit_codes`' (a copy of
//! mnemonic-io-lib's, kept in mr-codec for its no-CLI-deps rule).

#[allow(unused_imports)]
pub use mr_codec::app::exit_codes::*;

#[cfg(test)]
mod tests {
    use super::*;

    /// E105: `mr`'s codes are the spec's §3 numbers, the library's repair
    /// failure is `INVALID`, and clap's own code is never used (main maps
    /// a clap error through `clap_exit_code`).
    #[test]
    fn e105_mr_exit_codes_pinned() {
        assert_eq!(
            (
                OK, NO, INVALID, UNVERIFIED, REFUSED, REPAIRED, IO, USAGE, INTERNAL, STOPPED
            ),
            (0, 1, 2, 4, 8, 16, 32, 64, 101, 130)
        );
        assert_eq!(mr_codec::repair::EXIT_FAILED, INVALID);
        let e = clap::Error::new(clap::error::ErrorKind::UnknownArgument);
        assert_eq!(crate::clap_exit_code(&e), USAGE);
        let e = clap::Error::new(clap::error::ErrorKind::ArgumentConflict);
        assert_eq!(crate::clap_exit_code(&e), USAGE);
        // A secret refused on argv is 8 once; the flag is then cleared
        // (review N1).
        crate::SECRET_ON_ARGV.store(true, std::sync::atomic::Ordering::SeqCst);
        let e = clap::Error::new(clap::error::ErrorKind::ValueValidation);
        assert_eq!(crate::clap_exit_code(&e), REFUSED);
        let e = clap::Error::new(clap::error::ErrorKind::UnknownArgument);
        assert_eq!(crate::clap_exit_code(&e), USAGE);
        // Set, but clap reports another error: usage (final review M1).
        crate::SECRET_ON_ARGV.store(true, std::sync::atomic::Ordering::SeqCst);
        let e = clap::Error::new(clap::error::ErrorKind::UnknownArgument);
        assert_eq!(crate::clap_exit_code(&e), USAGE);
    }
}
