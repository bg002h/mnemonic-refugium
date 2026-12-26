//! `api::hand_out` (`design/SPEC_mr_codec_api_m0_remaining.md` section 4): an
//! address or a member with each guardrail refusal typed by kind, in a
//! receive or a mr1 §7a destination mode, and the longest lead on a lock-up
//! window refusal.
//!
//! The run itself is `mr address`'s or `mr member`'s: this file adds data
//! beside its outcome and makes no `Failure` of its own.

use crate::api::epoch::{LeadValue, LongestLead, LongestLeadRequest, longest_lead_and_axis};
use crate::api::{MemberForm, Outcome, capture, finish, lower};
use crate::app::common::Report;
use crate::app::io::Io;
use crate::app::member::RegistrationPolicy;
use crate::app::request::{AddressRequest, GuardRequest, MemberRequest};
use mr_codec::Network;
use mr_codec::guard::Guard;
use mr_codec::handout::Checks;

/// Which run this is (mr1 §7a step (2) forbids four consents on a
/// destination).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandOutMode {
    /// An address or member to receive at: every consent passes as given.
    Receive,
    /// A mr1 §7a destination: it "never takes `--open-slot`,
    /// `--accept-clamped`, `--accept-deadline` or `--beyond-horizon`".
    Destination,
}

/// What to hand out. Holds a request with a `SeedRequest`, so no `Clone` and
/// no `Debug`.
pub enum HandOutWhat {
    /// `mr address`.
    Address(AddressRequest),
    /// `mr member --as <form>` (never `--for-spend`).
    Member(MemberRequest, MemberForm),
}

/// [`hand_out`]'s inputs.
pub struct HandOutRequest {
    /// Receive, or a mr1 §7a destination.
    pub mode: HandOutMode,
    /// The address or the member asked for.
    pub what: HandOutWhat,
    /// The lead the epoch was chosen at, in seconds (the `--lead` of the
    /// `current` run that gave the epoch; the minimum lead when the epoch
    /// came from `first_receivable_epoch`).
    pub lead_used_seconds: i64,
}

/// The kinds refugium-wallet's Lane M names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RefusalKind {
    /// The open test refused the member (`--open-slot`).
    OpenMember,
    /// The order of paths changes (`--reorder-slot`).
    Reorder,
    /// A lock-up row handed out without its stored consent (`--lockup-slot`).
    MissingStoredConsent,
    /// A lock-up window shorter than the minimum lead (`--lockup-no-window`).
    ShortWindow,
    /// Any other guardrail (clamped, deadline, beyond horizon), or an error
    /// that is not a guardrail's: read [`HandOutRefusal::flag`].
    Other,
}

/// One guardrail refusal of a hand-out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandOutRefusal {
    /// Its kind.
    pub kind: RefusalKind,
    /// The guardrail's name (`Guard::name()`); empty for an error that is
    /// not a guardrail's.
    pub guard: String,
    /// The override flag that lifts the refusal; empty for an error that is
    /// not a guardrail's. Not always in `text`: read it here, never out of
    /// the text.
    pub flag: String,
    /// The refusal's text as the verb prints it (paths named by card seats).
    pub text: String,
}

/// What a run handed out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandedOut {
    /// `api::address`'s value: the address.
    Address(String),
    /// `api::member_policy`'s value: the registration policy.
    Policy(RegistrationPolicy),
    /// `--as descriptor` or `--as md1`: the report's stdout holds it.
    Printed,
}

/// The longest lead on a lock-up window refusal (mr1 §7a step (2)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WindowLead {
    /// Rerun at this lead: it is longer than the lead used. The rerun is a
    /// new hand-out: it may refuse for another guardrail (the open one sends
    /// the row to slot 0).
    Longer(LongestLead),
    /// `current` offers no lead longer than the lead used: this row's funds
    /// move by "Moving to a new set".
    NoLonger,
    /// The lead search itself failed: the longest lead is not known. Not a
    /// reason to move to a new set.
    Unknown,
}

/// A hand-out that ran.
pub struct HandOutRun {
    /// What `api::address` (or `mr member`) returns for the same request:
    /// the same report, code and failure.
    pub outcome: Outcome<Option<HandedOut>>,
    /// The guardrail refusals of the run, in printed order (the open one
    /// first). Empty when no guardrail refused, whatever `outcome` is.
    pub refusals: Vec<HandOutRefusal>,
    /// `Some` exactly when a refusal is of kind [`RefusalKind::ShortWindow`]
    /// and the card has an epoch axis: a card without one has the one epoch,
    /// so no lead gives another and no rerun is offered.
    pub window_lead: Option<WindowLead>,
    /// `handout::index_warning` when an address request's index is 1000 or
    /// more, whether or not the run passed (`mr address` prints it only on a
    /// run that passes the guardrails).
    pub index_warning: Option<String>,
}

/// [`hand_out`]'s result.
// The spec's type (section 4.2): `Ran` holds the run by value. One value
// exists per call, so the size of the larger variant costs nothing.
#[allow(clippy::large_enum_variant)]
pub enum HandOut {
    /// A `Destination` run was given a consent mr1 §7a step (2) forbids:
    /// nothing ran. The flags given, in `GuardRequest`'s field order.
    NotRun {
        /// The forbidden flags the request set.
        forbidden: Vec<&'static str>,
    },
    /// The run, with its typed refusals.
    Ran(HandOutRun),
}

/// The typed form of `checks`' refusals, in order; `in_card_seats` names a
/// text's paths by card seats, as the verb does before it prints it. The
/// kind is read from the guardrail's name ([`Guard::name`]); an error that
/// is not a guardrail's is `Other` with no guard and no flag.
pub fn refusals_of(checks: &Checks, in_card_seats: &dyn Fn(&str) -> String) -> Vec<HandOutRefusal> {
    checks
        .refusals
        .iter()
        .map(|e| {
            let (kind, guard, flag) = match e {
                mr_codec::Error::Guardrail { guard, flag, .. } => {
                    let kind = if *guard == Guard::Open.name() {
                        RefusalKind::OpenMember
                    } else if *guard == Guard::Reorder.name() {
                        RefusalKind::Reorder
                    } else if *guard == Guard::Lockup.name() {
                        RefusalKind::MissingStoredConsent
                    } else if *guard == Guard::LockupWindow.name() {
                        RefusalKind::ShortWindow
                    } else {
                        RefusalKind::Other
                    };
                    (kind, (*guard).to_owned(), (*flag).to_owned())
                }
                _ => (RefusalKind::Other, String::new(), String::new()),
            };
            HandOutRefusal {
                kind,
                guard,
                flag,
                text: in_card_seats(&e.to_string()),
            }
        })
        .collect()
}

/// The four consents a destination never takes that `g` sets, as flags, in
/// `GuardRequest`'s field order.
fn forbidden_on_destination(g: &GuardRequest) -> Vec<&'static str> {
    [
        (g.open_slot, "--open-slot"),
        (g.accept_clamped, "--accept-clamped"),
        (g.accept_deadline, "--accept-deadline"),
        (g.beyond_horizon, "--beyond-horizon"),
    ]
    .into_iter()
    .filter_map(|(set, flag)| set.then_some(flag))
    .collect()
}

/// What a lock-up window refusal says of the lead: `found` is
/// [`longest_lead`](crate::api::longest_lead)'s result (`Err` when the search itself failed), and
/// `lead_used` the lead the epoch was chosen at, in seconds.
fn window_lead_of(found: Result<Option<LongestLead>, ()>, lead_used: i64) -> WindowLead {
    match found {
        Err(()) => WindowLead::Unknown,
        Ok(Some(l)) if l.seconds > lead_used => WindowLead::Longer(l),
        Ok(_) => WindowLead::NoLonger,
    }
}

/// `mr address`, or `mr member --as <form>`, with each guardrail refusal
/// typed. For the same request, a run's `outcome` has the report, code and
/// failure of `api::address` (or of `mr member --as <form>`), byte for byte;
/// `refusals`, `window_lead` and `index_warning` are data beside it. The
/// epoch is the caller's (from `api::current` or
/// `api::first_receivable_epoch`): this call picks none.
///
/// In `Destination` mode a request that sets `open_slot`, `accept_clamped`,
/// `accept_deadline` or `beyond_horizon` is not run: `NotRun` names the
/// flags, and neither `io` nor the request's seeds are touched. It never
/// derives with `--for-spend`.
///
/// When a refusal is a lock-up window's, `window_lead` is the answer of
/// [`longest_lead`](crate::api::longest_lead) for the same card, chain, shape, slot and tip at the
/// request's minimum lead, read against `lead_used_seconds`; `None` on a card
/// with no epoch axis.
///
/// It does not say a wallet is right: an address handed out is still to be
/// checked on a signer's screen, as the report says.
///
/// **Stack**: call on a thread with at least `mr_codec::par::STACK_BYTES` of
/// stack.
///
/// **The minimum lead's "(the default)".** A text that names the minimum
/// lead in force says "(the default)" after it, and leaves off the remedy ",
/// or give the `--min-lead` you meant", unless the request's
/// `guards.min_lead_given` says that the caller chose it; the same in the run
/// and in the lead search. Every number, epoch and refusal kind is computed
/// from the caller's value.
///
/// A call names its network; this compiles:
///
/// ```no_run
/// use mr_codec::api::{self, AddressRequest, HandOutMode, HandOutRequest, HandOutWhat};
/// use mr_codec::api::{Network, ScriptedIo};
/// let req = HandOutRequest {
///     mode: HandOutMode::Receive,
///     what: HandOutWhat::Address(AddressRequest::default()),
///     lead_used_seconds: 2_592_000,
/// };
/// let mut io = ScriptedIo::new("");
/// let _ = api::hand_out(req, Network::Signet, &mut io);
/// ```
///
/// and the same call without it does not (there is no network-less call):
///
/// ```compile_fail
/// use mr_codec::api::{self, AddressRequest, HandOutMode, HandOutRequest, HandOutWhat};
/// use mr_codec::api::{Network, ScriptedIo};
/// let req = HandOutRequest {
///     mode: HandOutMode::Receive,
///     what: HandOutWhat::Address(AddressRequest::default()),
///     lead_used_seconds: 2_592_000,
/// };
/// let mut io = ScriptedIo::new("");
/// let _ = api::hand_out(req, &mut io);
/// ```
pub fn hand_out(req: HandOutRequest, network: Network, io: &mut dyn Io) -> HandOut {
    let guards = match &req.what {
        HandOutWhat::Address(a) => &a.guards,
        HandOutWhat::Member(m, _) => &m.guards,
    };
    if req.mode == HandOutMode::Destination {
        let forbidden = forbidden_on_destination(guards);
        if !forbidden.is_empty() {
            return HandOut::NotRun { forbidden };
        }
    }
    let (search, index) = lead_request(&req.what, guards.min_lead, guards.min_lead_given);
    let lead_used = req.lead_used_seconds;

    let mut cap = capture(io);
    let mut report = Report::default();
    let outcome = match req.what {
        HandOutWhat::Address(mut a) => {
            lower(&mut a.kits_updated);
            let result = crate::app::address::run(&a, network, &mut report, &mut cap);
            let address = cap.address.take().map(HandedOut::Address);
            finish(report, result, address)
        }
        HandOutWhat::Member(mut m, form) => {
            lower(&mut m.kits_updated);
            match crate::app::member::run(&m, form, false, network, &mut report, &mut cap) {
                Ok((code, policy)) => {
                    let value = match form {
                        MemberForm::Policy => policy.map(HandedOut::Policy),
                        MemberForm::Descriptor | MemberForm::Md1 => Some(HandedOut::Printed),
                    };
                    finish(report, Ok(code), value)
                }
                Err(f) => finish(report, Err(f), None),
            }
        }
    };
    let refusals = std::mem::take(&mut cap.handout_refusals);

    let window_lead = refusals
        .iter()
        .any(|r| r.kind == RefusalKind::ShortWindow)
        .then(|| match longest_lead_and_axis(search, network) {
            // One epoch: a rerun at another lead finds it again.
            Ok((_, false)) => None,
            Ok((found, true)) => Some(window_lead_of(Ok(found), lead_used)),
            Err(_) => Some(window_lead_of(Err(()), lead_used)),
        })
        .flatten();
    let index_warning = index
        .filter(|i| *i >= 1000)
        .map(mr_codec::handout::index_warning);
    HandOut::Ran(HandOutRun {
        outcome,
        refusals,
        window_lead,
        index_warning,
    })
}

fn lead_request(
    what: &HandOutWhat,
    min_lead_days: u32,
    min_lead_given: bool,
) -> (LongestLeadRequest, Option<u32>) {
    // The public fields the lead search and the index warning need, copied
    // one by one before the run consumes the request: never the request
    // itself, which holds seeds.

    let (card, chain, shape, slot, tip, index) = match what {
        HandOutWhat::Address(a) => (
            a.card.clone(),
            a.chain.clone(),
            a.shape,
            a.slot,
            a.tip,
            Some(a.index),
        ),
        HandOutWhat::Member(m, _) => (
            m.card.clone(),
            m.chain.clone(),
            m.shape,
            m.slot,
            m.tip,
            None,
        ),
    };
    (
        LongestLeadRequest {
            card,
            chain,
            shape,
            tip,
            slot,
            min_lead: LeadValue {
                seconds: i64::from(min_lead_days) * 86_400,
                text: format!("{min_lead_days}d"),
            },
            min_lead_given,
        },
        index,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::epoch::LeadSource;

    #[test]
    fn lead_search_carries_shape_and_chain_for_both_verbs() {
        let mut a = AddressRequest::default();
        let mut m = MemberRequest::default();
        for (shape, chain) in [(&mut a.shape, &mut a.chain), (&mut m.shape, &mut m.chain)] {
            *shape = Some(2);
            chain.card = vec!["first".into(), "second".into()];
        }
        for what in [
            HandOutWhat::Address(a),
            HandOutWhat::Member(m, MemberForm::Policy),
        ] {
            let (query, _) = lead_request(&what, 45, true);
            assert_eq!(query.shape, Some(2));
            assert_eq!(query.chain.card, ["first", "second"]);
            assert_eq!(query.min_lead.seconds, 45 * 86_400);
            assert!(query.min_lead_given);
        }
        let offered = LongestLead {
            seconds: 50 * 86_400,
            source: LeadSource::RefusalAtMost,
        };
        assert_eq!(
            window_lead_of(Ok(Some(offered)), 45 * 86_400),
            WindowLead::Longer(offered)
        );
    }

    #[test]
    fn window_lead_of_maps() {
        let lead = |seconds| LongestLead {
            seconds,
            source: LeadSource::Horizon,
        };
        // The search failed: not known.
        assert_eq!(window_lead_of(Err(()), 0), WindowLead::Unknown);
        // `current` offers none, or none longer than the lead used.
        assert_eq!(window_lead_of(Ok(None), 0), WindowLead::NoLonger);
        assert_eq!(
            window_lead_of(Ok(Some(lead(100))), 100),
            WindowLead::NoLonger
        );
        assert_eq!(
            window_lead_of(Ok(Some(lead(100))), 101),
            WindowLead::NoLonger
        );
        // A longer one: rerun at it.
        assert_eq!(
            window_lead_of(Ok(Some(lead(100))), 99),
            WindowLead::Longer(lead(100))
        );
    }
}
