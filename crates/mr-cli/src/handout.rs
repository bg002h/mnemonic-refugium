//! The flags the hand-out verbs share (`member`, `address`; spec §6, §7):
//! the tip and the guardrail consents.
//! `mr`'s part of this module; the rest is `mr_codec::app::handout`.

use clap::Args;
use mr_codec::Network;
use mr_codec::eval::{Lead, Tip};
use mr_codec::handout::Consents;

use crate::common::{Failure, Report};
use crate::request::{GuardRequest, TipRequest};
use std::mem::take;

/// `--height H --time T [--accept-tip]` (spec §7: "The tool never reads the
/// machine's clock").
#[derive(Args, Debug, Clone)]
pub struct TipArgs {
    /// The tip's block height (`blocks` in your node's `bitcoin-cli getblockchaininfo`).
    #[arg(long, value_name = "H", value_parser = crate::common::parse_height)]
    pub height: u32,
    /// The tip's median time past, unix seconds (any u32) (`mediantime` in your node's `bitcoin-cli getblockchaininfo`).
    #[arg(long, value_name = "T", value_parser = crate::common::parse_time)]
    pub time: u32,
    /// Accept a tip whose height and time disagree with this release's
    /// anchor by more than 180 days.
    #[arg(long)]
    pub accept_tip: bool,
}

impl crate::handout::TipArgs {
    /// B1-2: moves every field into a `TipRequest` (the secrets moved, never copied),
    /// leaving this empty.
    pub fn take_request(&mut self) -> TipRequest {
        let crate::handout::TipArgs {
            height,
            time,
            accept_tip,
        } = self;
        TipRequest {
            height: take(height),
            time: take(time),
            accept_tip: take(accept_tip),
        }
    }

    /// B1-3: a copy as a `TipRequest` (public values only).
    pub fn request(&self) -> TipRequest {
        let crate::handout::TipArgs {
            height,
            time,
            accept_tip,
        } = self;
        TipRequest {
            height: *height,
            time: *time,
            accept_tip: *accept_tip,
        }
    }

    /// [`TipRequest::tip`] on this run's values.
    pub fn tip(&self) -> Tip {
        self.request().tip()
    }

    /// [`TipRequest::check`] on this run's values.
    pub fn check(
        &self,
        network: Network,
        refuse: bool,
        info: &mut Vec<String>,
        r: &mut Report,
    ) -> Result<Tip, Failure> {
        self.request().check(network, refuse, info, r)
    }
}

/// `--min-lead L`: whole days, optionally written with a `d`.
pub fn parse_days(s: &str) -> Result<u32, String> {
    let d = s.strip_suffix('d').unwrap_or(s);
    if d.is_empty() || !d.bytes().all(|b| b.is_ascii_digit()) {
        return Err("a number of days (e.g. 30)".to_owned());
    }
    d.parse().map_err(|_| "too many days".to_owned())
}

/// The guardrail consents and `--min-lead` (spec §6).
#[derive(Args, Debug, Clone, Default)]
pub struct GuardArgs {
    /// Hand out an open member (some key spends sooner than the template
    /// allows).
    #[arg(long)]
    pub open_slot: bool,
    /// Accept a lock clamped at its minimum by a shift, to-deadline or
    /// add-deadline (prints "spendable immediately by").
    #[arg(long)]
    pub accept_clamped: bool,
    /// Accept a member whose paths open in another order than at slot 0.
    #[arg(long)]
    pub reorder_slot: bool,
    /// Hand out a lock-up slot (no path spends without a lock).
    #[arg(long)]
    pub lockup_slot: bool,
    /// Accept a lock-up window shorter than --min-lead.
    #[arg(long)]
    pub lockup_no_window: bool,
    /// Accept a deadline already past or closer than --min-lead.
    #[arg(long)]
    pub accept_deadline: bool,
    /// Hand out a member beyond the heir's default scan.
    #[arg(long)]
    pub beyond_horizon: bool,
    /// The minimum lead, in days (default 30).
    #[arg(long, value_name = "L", value_parser = parse_days, default_value = mr_codec::current::DEFAULT_MIN_LEAD_DAYS)]
    pub min_lead: u32,
}

impl crate::handout::GuardArgs {
    /// B1-2: moves every field into a `GuardRequest` (the secrets moved, never copied),
    /// leaving this empty.
    pub fn take_request(&mut self) -> GuardRequest {
        let crate::handout::GuardArgs {
            open_slot,
            accept_clamped,
            reorder_slot,
            lockup_slot,
            lockup_no_window,
            accept_deadline,
            beyond_horizon,
            min_lead,
        } = self;
        GuardRequest {
            open_slot: take(open_slot),
            accept_clamped: take(accept_clamped),
            reorder_slot: take(reorder_slot),
            lockup_slot: take(lockup_slot),
            lockup_no_window: take(lockup_no_window),
            accept_deadline: take(accept_deadline),
            beyond_horizon: take(beyond_horizon),
            min_lead: take(min_lead),
            min_lead_given: crate::common::min_lead_given(),
        }
    }

    /// B1-3: a copy as a `GuardRequest` (public values only).
    pub fn request(&self) -> GuardRequest {
        let crate::handout::GuardArgs {
            open_slot,
            accept_clamped,
            reorder_slot,
            lockup_slot,
            lockup_no_window,
            accept_deadline,
            beyond_horizon,
            min_lead,
        } = self;
        GuardRequest {
            open_slot: *open_slot,
            accept_clamped: *accept_clamped,
            reorder_slot: *reorder_slot,
            lockup_slot: *lockup_slot,
            lockup_no_window: *lockup_no_window,
            accept_deadline: *accept_deadline,
            beyond_horizon: *beyond_horizon,
            min_lead: *min_lead,
            min_lead_given: crate::common::min_lead_given(),
        }
    }

    /// [`GuardRequest::consents`] on this run's values.
    pub fn consents(&self) -> Consents {
        self.request().consents()
    }

    /// [`GuardRequest::lead`] on this run's values.
    pub fn lead(&self) -> Lead {
        self.request().lead()
    }
}
