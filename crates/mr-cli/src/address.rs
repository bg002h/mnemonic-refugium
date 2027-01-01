//! `mr address <mr1> --epoch E --slot S --index I (--keys … | --seeds …)
//! --height H --time T [--change] […]` (spec §7 `address`): read-only
//! address derivation, to check a receive or presigned-move destination
//! before using it.
//! `mr`'s part of this module; the rest is `mr_codec::app::address`.

#[allow(unused_imports)]
pub use mr_codec::app::address::*;

use clap::Args;
use mr_codec::Network;

use crate::common::{CardString, Failure, Report};
use crate::handout::{GuardArgs, TipArgs};
use crate::request::AddressRequest;
use crate::seat::{self, KeyArgs, SeedArgs};
use std::mem::take;

/// `address`'s arguments.
#[derive(Args)]
pub struct AddressArgs {
    /// The card's strings (one, or each chunk of a chunked card).
    #[arg(required = true, num_args = 1.., value_name = "mr1", value_parser = CardString { mr1_only: true, md1: false })]
    pub card: Vec<String>,
    /// The epoch E.
    #[arg(long, value_name = "E", value_parser = crate::common::parse_epoch)]
    pub epoch: u64,
    /// The slot S.
    #[arg(long, value_name = "S", value_parser = crate::common::parse_slot)]
    pub slot: usize,
    /// The shape k of a card with two or more shapes (0 … K − 1; default
    /// 0).
    #[arg(long, value_name = "k")]
    pub shape: Option<usize>,
    /// The address index I (unhardened: 0 … 2,147,483,647).
    #[arg(long, value_name = "I", value_parser = crate::common::parse_index)]
    pub index: u32,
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
    /// The `<n>=<passphrase>` entries `mr` read from those flags (never a flag).
    #[arg(skip)]
    pub passphrase: Vec<zeroize::Zeroizing<String>>,
    /// The flag that gave each `passphrase` entry (never a flag).
    #[arg(skip)]
    pub passphrase_flag: Vec<&'static str>,
    #[command(flatten)]
    pub tip: TipArgs,
    /// The change chain (/c+1/*) instead of the receive chain.
    #[arg(long)]
    pub change: bool,
    #[command(flatten)]
    pub guards: GuardArgs,
    /// Go on with key plates that name another wallet than the one the keys make.
    #[arg(long)]
    pub accept_tie_mismatch: bool,
    /// Use seeds nothing on the card confirms.
    #[arg(long)]
    pub accept_unconfirmed_seeds: bool,
    #[command(flatten)]
    pub seat_checks: seat::SeatCheckArgs,
    /// The minimum sensible deposit to print, in sat (replaces the
    /// reference figure).
    #[arg(long, value_name = "sats")]
    pub min_deposit: Option<u64>,
    /// Declare this card's hot device lost or stolen (§7a): refuses at every
    /// row.
    #[arg(long)]
    pub compromised: bool,
    #[command(flatten)]
    pub chain: crate::common::ChainArgs,
    /// The card's digest (16 hex digits), given only once every holder has
    /// told you that `mr verify --digest` passed at their kit: an address of
    /// an addendum or a successor needs it.
    #[arg(long, value_name = "digest", value_parser = crate::common::parse_kits_updated)]
    pub kits_updated: Option<String>,
}

impl crate::address::AddressArgs {
    /// B1-2: moves every field into a `AddressRequest` (the secrets moved, never copied),
    /// leaving this empty.
    pub fn take_request(&mut self) -> AddressRequest {
        let crate::address::AddressArgs {
            card,
            epoch,
            slot,
            shape,
            index,
            keys,
            seeds,
            passphrase_stdin: _,
            passphrase_file: _,
            passphrase_exact: _,
            passphrase,
            passphrase_flag,
            tip,
            change,
            guards,
            accept_tie_mismatch,
            accept_unconfirmed_seeds,
            seat_checks,
            min_deposit,
            compromised,
            chain,
            kits_updated,
        } = self;
        AddressRequest {
            card: take(card),
            epoch: take(epoch),
            slot: take(slot),
            shape: take(shape),
            index: take(index),
            keys: keys.take_request(),
            seeds: seeds.take_request(),
            passphrase: take(passphrase),
            passphrase_flag: take(passphrase_flag),
            tip: tip.take_request(),
            change: take(change),
            guards: guards.take_request(),
            accept_tie_mismatch: take(accept_tie_mismatch),
            accept_unconfirmed_seeds: take(accept_unconfirmed_seeds),
            seat_checks: seat_checks.take_request(),
            min_deposit: take(min_deposit),
            compromised: take(compromised),
            chain: chain.take_request(),
            kits_updated: take(kits_updated),
        }
    }
}

/// Runs `mr address` on its parsed flags (design/SPEC_mr_codec_api.md section 4.3).
pub fn run_args(a: &mut AddressArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
    let o = mr_codec::api::address(
        a.take_request(),
        network,
        &mut crate::terminal::TerminalIo::default(),
    );
    *r = o.report;
    o.result.map(|(code, _)| code)
}
