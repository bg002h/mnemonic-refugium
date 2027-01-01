//! `mr verify <mr1> [--set-id ID] [--digest D] [--against <md1>] [--keys
//! <mk1…|records>] [--seeds … [--seed-language <n>=<lang> …]
//! [--accept-seed-language <n> …]]` (spec §7 `verify`).
//! `mr`'s part of this module; the rest is `mr_codec::app::verify`.

#[allow(unused_imports)]
pub use mr_codec::app::verify::*;

use clap::Args;
use mr_codec::Network;

use crate::common::{CardString, Failure, Report};
use crate::request::VerifyRequest;
use crate::seat::{self, KeyArgs, SeedArgs};
use std::mem::take;

/// `verify`'s arguments.
#[derive(Args)]
pub struct VerifyArgs {
    /// The card's strings (one, or each chunk of a chunked card).
    #[arg(required_unless_present = "seat_lines", num_args = 1.., value_name = "mr1", value_parser = CardString { mr1_only: false, md1: false })]
    pub card: Vec<String>,
    /// Check `--seeds` against the seat-key lines of a sealed or
    /// executor-mode heir's kit, reading no card: a file, or the text
    /// itself; only lines that begin "seat key:" are read. `-` reads stdin; a file named `-` is `./-`.
    #[arg(long, value_name = "lines", conflicts_with = "chain_card")]
    pub seat_lines: Option<String>,
    /// Fails unless the card's set id is ID (16 hex digits).
    #[arg(long, value_name = "ID", value_parser = parse_set_id)]
    pub set_id: Option<String>,
    /// Fails unless the card digest is D (16 hex digits, not `export`'s
    /// 8-digit `[card …]` prefix): proves this engraving.
    #[arg(long, value_name = "D", value_parser = parse_digest)]
    pub digest: Option<String>,
    /// Checks that member (0, 0) matches this md1 card (its strings in one
    /// value, separated by spaces).
    #[arg(long, value_name = "md1")]
    pub against: Option<String>,
    #[command(flatten)]
    pub keys: KeyArgs,
    #[command(flatten)]
    pub seeds: SeedArgs,
    /// A seed's BIP-39 passphrase, one line read from stdin after the seeds (echo off on a terminal): give `<n>` (its input position) or `<letter>` (a letter one given seed has), never the passphrase itself
    #[arg(long, value_name = "n", allow_hyphen_values = true)]
    pub passphrase_stdin: Vec<String>,
    /// A seed's BIP-39 passphrase, read from a file: give `<n>=<path>` (`<n>` its input position) or `<letter>=<path>` (a letter one given seed has); one line end at the file's end is dropped. `-` reads stdin; a file named `-` is `./-`.
    #[arg(long, value_name = "n>=<path", allow_hyphen_values = true)]
    pub passphrase_file: Vec<String>,
    /// Take every passphrase of this command exactly as given, a space or tab at its start or end included (without this, those characters are removed, with a note)
    #[arg(long)]
    pub passphrase_exact: bool,
    /// The flag that gave each `passphrase` entry (never a flag).
    #[arg(skip)]
    pub passphrase_flag: Vec<&'static str>,
    #[command(flatten)]
    pub seat_checks: seat::SeatCheckArgs,
    #[command(flatten)]
    pub chain: crate::common::ChainArgs,
    /// The parentage form: the hot child's public record this card was
    /// minted from, `<letter>/<12|24>/<i>[=<child>]` (the child's
    /// letter A … P or its word 1, optional).
    #[arg(
        long,
        value_name = "letter/12|24/i[=child]",
        requires_all = ["hot_key", "hot_parent_passphrase"],
        conflicts_with_all = ["digest", "set_id", "chain_card", "seat_check"],
        value_parser = parse_hot_record
    )]
    pub hot_record: Option<String>,
    /// The hot child's `[fingerprint/path]xpub` records, as the mint was
    /// given them.
    #[arg(long, value_name = "record", num_args = 1.., requires = "hot_record", value_parser = crate::create::parse_hot_key)]
    pub hot_key: Vec<String>,
    /// Whether seed L had a passphrase when the hot child was made.
    #[arg(long, value_name = "yes|no", requires = "hot_record", value_parser = ["yes", "no"])]
    pub hot_parent_passphrase: Option<String>,
    /// Refused (exit 8): give a seed's passphrase with `--passphrase-stdin`
    /// or `--passphrase-file`
    #[arg(
        long,
        value_name = "n>=<-",
        requires = "hot_record",
        allow_hyphen_values = true,
        value_parser = zeroizing
    )]
    pub passphrase: Vec<zeroize::Zeroizing<String>>,
    /// Seed L's master fingerprint, as the mint was given it.
    #[arg(long, value_name = "fp", requires = "hot_record", value_parser = crate::create::parse_hot_parent_fp)]
    pub hot_parent_fp: Option<String>,
    /// A history card the mint was given with `--sibling` (a chunked
    /// card's strings in one value, separated by spaces).
    #[arg(long, value_name = "mr1|md1", requires = "hot_record", value_parser = crate::common::SiblingCard)]
    pub sibling: Vec<String>,
    /// The keys of the `--sibling` or `--bundle-card` before it.
    #[arg(long, value_name = "keys", num_args = 1.., requires = "hot_record")]
    pub sibling_keys: Vec<String>,
    /// A history card the mint was given with `--bundle-card`.
    #[arg(long, value_name = "mr1|md1", requires = "hot_record", value_parser = crate::common::SiblingCard)]
    pub bundle_card: Vec<String>,
    /// A retired child of the parent, as the mint was given it.
    #[arg(long, value_name = "letter/12|24/i", requires = "hot_record")]
    pub retire_child: Vec<String>,
    /// A given card declared compromised, as the mint was given it.
    #[arg(long, value_name = "set-id", requires = "hot_record")]
    pub compromised: Vec<String>,
    /// `--first-hot-child`, as the mint was given it.
    #[arg(long, value_name = "letter", requires = "hot_record")]
    pub first_hot_child: Vec<String>,
    /// `--hot-on`, as the mint was given it.
    #[arg(long, value_name = "set-id", requires = "hot_record")]
    pub hot_on: Vec<String>,
    /// The given cards in command-line order (`create`'s
    /// [`crate::create::CreateArgs::card_order`]).
    #[arg(skip)]
    pub card_order: Vec<(bool, usize)>,
    /// For each `--sibling-keys` value, the card flag before it.
    #[arg(skip)]
    pub key_owner: Vec<Option<usize>>,
}

impl crate::verify::VerifyArgs {
    /// B1-2: moves every field into a `VerifyRequest` (the secrets moved, never copied),
    /// leaving this empty.
    pub fn take_request(&mut self) -> VerifyRequest {
        let crate::verify::VerifyArgs {
            card,
            seat_lines,
            set_id,
            digest,
            against,
            keys,
            seeds,
            passphrase_stdin: _,
            passphrase_file: _,
            passphrase_exact: _,
            passphrase_flag,
            seat_checks,
            chain,
            hot_record,
            hot_key,
            hot_parent_passphrase,
            passphrase,
            hot_parent_fp,
            sibling,
            sibling_keys,
            bundle_card,
            retire_child,
            compromised,
            first_hot_child,
            hot_on,
            card_order,
            key_owner,
        } = self;
        VerifyRequest {
            card: take(card),
            seat_lines: take(seat_lines),
            set_id: take(set_id),
            digest: take(digest),
            against: take(against),
            keys: keys.take_request(),
            seeds: seeds.take_request(),
            passphrase_flag: take(passphrase_flag),
            seat_checks: seat_checks.take_request(),
            chain: chain.take_request(),
            hot_record: take(hot_record),
            hot_key: take(hot_key),
            hot_parent_passphrase: take(hot_parent_passphrase),
            passphrase: take(passphrase),
            hot_parent_fp: take(hot_parent_fp),
            sibling: take(sibling),
            sibling_keys: take(sibling_keys),
            bundle_card: take(bundle_card),
            retire_child: take(retire_child),
            compromised: take(compromised),
            first_hot_child: take(first_hot_child),
            hot_on: take(hot_on),
            card_order: take(card_order),
            key_owner: take(key_owner),
        }
    }
}

/// A `--passphrase` value of the clap flag, kept in memory that scrubs itself.
fn zeroizing(s: &str) -> Result<zeroize::Zeroizing<String>, String> {
    Ok(zeroize::Zeroizing::new(s.to_owned()))
}

/// The refusal of `verify --passphrase` (exit 8, errata E105), before any question
/// (spec section 18 item 7 (g)); `l` is the letter of `--hot-record`.
pub fn passphrase_refused(l: char) -> Failure {
    Failure::refused(format!(
        "`verify` takes no `--passphrase`: give seed {l}'s passphrase with `--passphrase-stdin {l}` or `--passphrase-file {l}=PATH`, or type it at the prompt `--hot-parent-passphrase yes` asks with when neither is given; if it begins or ends with a space, add `--passphrase-exact`; a passphrase is never typed on the command line"
    ))
}

/// Runs `mr verify` on its parsed flags (design/SPEC_mr_codec_api.md section 4.3).
pub fn run_args(a: &mut VerifyArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
    let o = mr_codec::api::verify(
        a.take_request(),
        network,
        // Errata E196: the parentage form's prompt reads a passphrase.
        &mut crate::terminal::TerminalIo::reading(
            a.passphrase_exact,
            "give `--hot-parent-passphrase no`",
        ),
    );
    *r = o.report;
    o.result.map(|(code, _)| code)
}

impl Drop for VerifyArgs {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        // A `--hot-record` value may carry the child's word 1.
        self.hot_record.zeroize();
        // A `--passphrase` value is seed L's passphrase.
        self.passphrase.zeroize();
    }
}

impl VerifyArgs {
    /// Records the order of the card flags and `--sibling-keys` values.
    pub fn record_order(&mut self, m: &clap::ArgMatches) {
        (self.card_order, self.key_owner) = crate::create::card_order(m);
    }
}

/// A parentage-form `--hot-record` value's syntax (spec §7 `verify`): as
/// `create`'s, its word optional; a usage error quoting no part of it.
fn parse_hot_record(s: &str) -> Result<String, String> {
    mr_codec::hotrecord::split_value(s, false).map(|_| s.to_owned())
}

/// A `--set-id` or `--digest` value: exactly 16 hex digits (spec §7's
/// output allowlist L8701: "`verify --set-id` and `--digest` 16"). Any
/// other length, an 8-digit prefix such as `export`'s `[card …]` included,
/// is the parser's error (exit 2), never quoted (errata E47, E52 R2-15).
/// `note` follows the text: the digest's names `export`'s prefix, the set
/// id's nothing ("Minors M1: review r1 fold" N-2).
fn parse_id(s: &str, note: &str) -> Result<String, String> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("not hex".to_owned());
    }
    if s.len() != 16 {
        return Err(format!(
            "{} hex digits; it takes the full 16 hex digits, as `mr decode` and `mr verify` print them{note}",
            s.len()
        ));
    }
    Ok(s.to_ascii_lowercase())
}

/// `--set-id`'s parser ([`parse_id`]).
fn parse_set_id(s: &str) -> Result<String, String> {
    parse_id(s, "")
}

/// `--digest`'s parser ([`parse_id`]): `export`'s `[card …]` is its prefix.
fn parse_digest(s: &str) -> Result<String, String> {
    parse_id(s, " (`export`'s `[card …]` shows only the first 8)")
}
