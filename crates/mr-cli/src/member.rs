//! `mr member <mr1> --epoch E --slot S (--keys … | --seeds …) --height H
//! --time T [--as descriptor|md1|policy] […]` (spec §7 `member`): one
//! member, as split-chain descriptors, an md1 card, or a BIP 388 policy;
//! with `--for-spend`, the source of a spend (§6, §7a).

use std::mem::take;

use clap::{Args, ValueEnum};
use mr_codec::Network;
use mr_codec::app::member::MemberForm;
use mr_codec::app::request::MemberRequest;

use crate::common::{CardString, Failure, Report};
use crate::handout::{GuardArgs, TipArgs};
use crate::seat::{self, KeyArgs, SeedArgs};

/// `--as`.
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Form {
    /// Split-chain, checksummed descriptors (receive, change).
    #[default]
    Descriptor,
    /// The member's md1 card (chunked if needed).
    Md1,
    /// A BIP 388 wallet policy for signer registration.
    Policy,
}

/// `member`'s arguments.
#[derive(Args)]
pub struct MemberArgs {
    /// The card's strings (one, or each chunk of a chunked card).
    #[arg(required = true, num_args = 1.., value_name = "mr1", value_parser = CardString { mr1_only: true, md1: false })]
    pub card: Vec<String>,
    /// The epoch E.
    #[arg(long, value_name = "E", value_parser = crate::common::parse_epoch)]
    pub epoch: u64,
    /// The shape k of a card with two or more shapes (0 … K − 1; default
    /// 0).
    #[arg(long, value_name = "k")]
    pub shape: Option<usize>,
    /// The slot S.
    #[arg(long, value_name = "S", value_parser = crate::common::parse_slot)]
    pub slot: usize,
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
    /// The output form.
    #[arg(long = "as", value_enum, default_value_t = Form::Descriptor, value_name = "form")]
    pub form: Form,
    #[command(flatten)]
    pub guards: GuardArgs,
    /// Print the member as the source of a spend: importdescriptors JSON
    /// (inactive, timestamp 0) on stdout, the spend recipe on stderr; skips
    /// the tip check, the deadline and horizon guardrails and the hand-out
    /// consents, but an open slot still needs --open-slot.
    #[arg(long)]
    pub for_spend: bool,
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
    /// Declare this card's hot device lost or stolen (§7a): refuses unless
    /// --for-spend, which prints the destination rule.
    #[arg(long)]
    pub compromised: bool,
    #[command(flatten)]
    pub chain: crate::common::ChainArgs,
    /// With --for-spend, import the indexes up to the end of window k, as
    /// `mr export --next k` searched it: 0 … k·1000 + 999 (default 0 … 999;
    /// one import takes 1,000,000 indexes, the last ones).
    #[arg(long, value_name = "k", value_parser = parse_window, requires = "for_spend")]
    pub next: Option<u64>,
    /// The card's digest (16 hex digits), given only once every holder has
    /// told you that `mr verify --digest` passed at their kit: a member of
    /// an addendum or a successor needs it (not with --for-spend).
    #[arg(long, value_name = "digest", value_parser = crate::common::parse_kits_updated, conflicts_with = "for_spend")]
    pub kits_updated: Option<String>,
}

impl crate::member::MemberArgs {
    /// B1-2: moves the sixteen request fields (the secrets moved, never copied),
    /// leaving `form` and `for_spend` and the rest empty.
    pub fn take_request(&mut self) -> MemberRequest {
        let crate::member::MemberArgs {
            card,
            epoch,
            shape,
            slot,
            keys,
            seeds,
            passphrase_stdin: _,
            passphrase_file: _,
            passphrase_exact: _,
            passphrase,
            passphrase_flag,
            tip,
            form: _,
            guards,
            for_spend: _,
            accept_tie_mismatch,
            accept_unconfirmed_seeds,
            seat_checks,
            min_deposit,
            compromised,
            chain,
            next,
            kits_updated,
        } = self;
        MemberRequest {
            card: take(card),
            epoch: take(epoch),
            shape: take(shape),
            slot: take(slot),
            keys: keys.take_request(),
            seeds: seeds.take_request(),
            passphrase: take(passphrase),
            passphrase_flag: take(passphrase_flag),
            tip: tip.take_request(),
            guards: guards.take_request(),
            accept_tie_mismatch: take(accept_tie_mismatch),
            accept_unconfirmed_seeds: take(accept_unconfirmed_seeds),
            seat_checks: seat_checks.take_request(),
            min_deposit: take(min_deposit),
            compromised: take(compromised),
            chain: chain.take_request(),
            next: take(next),
            kits_updated: take(kits_updated),
        }
    }
}

/// `--next`: the library's reason, without the value (errata E47).
fn parse_window(s: &str) -> Result<u64, String> {
    mr_codec::export::parse_member_window(s).map_err(crate::export::next_reason)
}

/// Runs `mr member` on its parsed flags: `--as policy` without `--for-spend`
/// through `mr_codec::api::member_policy` (design/SPEC_mr_codec_api.md section 3.12),
/// every other form through `mr_codec::app::member::run`.
pub fn run_args(a: &mut MemberArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
    if a.form == Form::Policy && !a.for_spend {
        let o = mr_codec::api::member_policy(
            a.take_request(),
            network,
            &mut crate::terminal::TerminalIo::default(),
        );
        *r = o.report;
        return o.result.map(|(code, _)| code);
    }
    let form = match a.form {
        Form::Descriptor => MemberForm::Descriptor,
        Form::Md1 => MemberForm::Md1,
        Form::Policy => MemberForm::Policy,
    };
    mr_codec::app::member::run(
        &a.take_request(),
        form,
        a.for_spend,
        network,
        r,
        &mut crate::terminal::TerminalIo::default(),
    )
    .map(|(code, _)| code)
}
