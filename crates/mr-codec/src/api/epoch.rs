//! `api::current` and `api::longest_lead` (`design/SPEC_mr_codec_api_m0_remaining.md`
//! section 3): `mr current`'s answer per slot as data, and the lead mr1 §7a
//! step (2) tells the holder to rerun at.
//!
//! Neither call makes a `Failure` of its own: one reaches the caller only as
//! the value an existing function returned.

use crate::app::common::{self, ChainUse, Failure, Report};
use crate::app::request::{ChainRequest, TipRequest};
use mr_codec::Network;
use mr_codec::current::{self, Boundary, LeadFacts, Outcome, Query};
use mr_codec::guard::{self, SECONDS_PER_YEAR};
use mr_codec::header::OwnMark;

/// A duration as `current::Query` takes it: seconds, and the text `mr`'s
/// lines repeat (`2y`, `30`).
#[derive(Debug, Clone)]
pub struct LeadValue {
    /// The duration in seconds.
    pub seconds: i64,
    /// The duration as `mr current` would be given it; the answer's texts
    /// repeat it.
    pub text: String,
}

/// `mr current`'s inputs. No field is secret.
#[derive(Debug, Clone)]
pub struct CurrentRequest {
    /// The card's strings (one, or each chunk of a chunked card).
    pub card: Vec<String>,
    /// The other cards of the chain (`--card`).
    pub chain: ChainRequest,
    /// The shape k of a card with two or more shapes (`--shape`; default 0).
    pub shape: Option<usize>,
    /// The tip (`--height`, `--time`, `--accept-tip`).
    pub tip: TipRequest,
    /// The lead (`--lead`).
    pub lead: LeadValue,
    /// The minimum lead (`--min-lead`; `mr`'s default is 30 days, text `30`).
    pub min_lead: LeadValue,
    /// Whether the caller chose `min_lead` (`--min-lead` typed): a text that
    /// names it then leaves off "(the default)" and offers another value.
    pub min_lead_given: bool,
    /// The slot S (`--slot`); `None` answers slot 0 and each own-wallet row.
    pub slot: Option<usize>,
    /// Answer an epoch beyond the heir's default scan (`--beyond-horizon`).
    pub beyond_horizon: bool,
}

/// What `mr current` answers, as data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentAnswer {
    /// The shape answered.
    pub shape: usize,
    /// The card has no epoch axis (`mr` prints `current::EPOCHLESS`).
    pub epochless: bool,
    /// The chain's stderr notes, in `mr`'s order.
    pub notes: Vec<String>,
    /// The warnings of the run before its slots: the card's, the tip
    /// check's, the floored lead's (each slot's own are in its result).
    pub warnings: Vec<String>,
    /// The tip check's stdout lines ("tip = …").
    pub tip_lines: Vec<String>,
    /// One per slot asked, in `mr`'s order.
    pub slots: Vec<SlotAnswer>,
}

/// One slot's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotAnswer {
    /// The slot.
    pub slot: usize,
    /// Answered as a marked (own-wallet) row: no `slot` was given and the
    /// shape's own-wallet field marks this row.
    pub own_wallet: bool,
    /// What `current` found.
    pub result: SlotResult,
    /// The lead facts of the same run.
    pub facts: LeadFacts,
}

/// What `current` found for a slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotResult {
    /// An epoch.
    Epoch {
        /// The epoch.
        epoch: u64,
        /// `current::Answer`'s lines, the paths named by card seats.
        lines: Vec<String>,
        /// `current::Answer`'s warnings, the paths named by card seats.
        warnings: Vec<String>,
        /// The epoch-move boundary of the answered member, when it has one.
        boundary: Option<Boundary>,
        /// `current::migration_line`'s line; on a card that a successor given
        /// replaces, `chain_text::current_retired`.
        migration: String,
        /// Whether the answered row is an open row (`current::is_open_row`).
        open_row: bool,
        /// The lines an open row adds (`handout::migrating_lines`); empty
        /// otherwise, and on a card that a successor given replaces.
        migrating: Vec<String>,
    },
    /// `current`'s refusal for this slot: its text as `current::answer`
    /// gives it (`mr` may label it with the slot).
    Refused {
        /// The refusal's text.
        text: String,
    },
    /// `current::TIME_MEMBERS_ENDED`.
    TimeMembersEnded,
}

/// `mr current` as data: for slot `req.slot`, or for slot 0 and each
/// own-wallet row, the nearest epoch whose every absolute lock is at least
/// `req.lead` away, with the lines `mr current` prints and the lead facts of
/// the run. It takes no `Io`: `mr current` asks nothing and prints nothing
/// at once. An error that ends `mr current` (the card, the chain, the shape,
/// the tip, a slot the card lacks) is the `Failure` the library made for it,
/// passed on. A later error discards earlier slot results, including their refusal texts.
///
/// It does not return `mr current`'s report or exit code, and it does not
/// label a marked row's refusal as `mr` does.
///
/// **Stack**: call on a thread with at least `mr_codec::par::STACK_BYTES` of
/// stack.
///
/// **The minimum lead's "(the default)".** A text that names the minimum
/// lead in force (the within-scan refusal) says "(the default)" after it,
/// and leaves off the remedy ", or give the `--min-lead` you meant", unless
/// `req.min_lead_given` says that the caller chose it. The field reaches
/// texts only: the number printed is the caller's, and every epoch, lead and
/// verdict is computed from the caller's value.
///
/// A call names its network; this compiles:
///
/// ```no_run
/// use mr_codec::api::{self, ChainRequest, CurrentRequest, LeadValue, Network, TipRequest};
/// let req = CurrentRequest {
///     card: vec![],
///     chain: ChainRequest::default(),
///     shape: None,
///     tip: TipRequest::default(),
///     lead: LeadValue { seconds: 63_115_200, text: "2y".into() },
///     min_lead: LeadValue { seconds: 2_592_000, text: "30".into() },
///     min_lead_given: false,
///     slot: None,
///     beyond_horizon: false,
/// };
/// let _ = api::current(req, Network::Signet);
/// ```
///
/// and the same call without it does not (there is no network-less call):
///
/// ```compile_fail
/// use mr_codec::api::{self, ChainRequest, CurrentRequest, LeadValue, Network, TipRequest};
/// let req = CurrentRequest {
///     card: vec![],
///     chain: ChainRequest::default(),
///     shape: None,
///     tip: TipRequest::default(),
///     lead: LeadValue { seconds: 63_115_200, text: "2y".into() },
///     min_lead: LeadValue { seconds: 2_592_000, text: "30".into() },
///     min_lead_given: false,
///     slot: None,
///     beyond_horizon: false,
/// };
/// let _ = api::current(req);
/// ```
pub fn current(req: CurrentRequest, network: Network) -> Result<CurrentAnswer, Failure> {
    let parts = CurrentParts {
        card: &req.card,
        chain: &req.chain,
        shape: req.shape,
        tip: req.tip,
        min_lead: &req.min_lead,
        min_lead_given: req.min_lead_given,
        slot: req.slot,
        beyond_horizon: req.beyond_horizon,
    };
    run_current(parts, &|_| req.lead.clone(), network).map(|x| x.0)
}

/// A request's fields but the lead, which [`run_current`] asks for once it
/// knows the card's horizon.
struct CurrentParts<'a> {
    card: &'a [String],
    chain: &'a ChainRequest,
    shape: Option<usize>,
    tip: TipRequest,
    min_lead: &'a LeadValue,
    min_lead_given: bool,
    slot: Option<usize>,
    beyond_horizon: bool,
}

/// `mr current`'s run (`mr-cli/src/current.rs` `run`), each step the
/// library call it makes, in its order; `lead` is called once with the
/// card's horizon in years, which is also returned. The card is read once.
fn run_current(
    parts: CurrentParts<'_>,
    lead: &dyn Fn(u32) -> LeadValue,
    network: Network,
) -> Result<(CurrentAnswer, u32), Failure> {
    // The notes and warnings a `Report` would print; copied into the answer.
    let mut scratch = Report::default();
    let cards = common::read_chain_cards(parts.card, &parts.chain.card, network)?;
    let card = cards[0].clone();
    let ch = common::chain_checks(&cards, ChainUse::Warn, &mut scratch)?;
    // Spec §5d: AT1 or AT2 first on stderr, then a later card's line.
    let mut first: Vec<String> = mr_codec::chain::room_line(&ch, &cards)
        .into_iter()
        .collect();
    if card.header.link.is_some() {
        first.push(mr_codec::chain_text::current_later_card(
            &card.digest().to_hex(),
        ));
    }
    scratch.first_notes(first);
    for w in &card.warnings {
        scratch.warn(w.to_string());
    }
    let shape = common::card_shape(&card, parts.shape)?;
    let printed_shape = common::printed_shape(&card, parts.shape);
    let mut tip_lines: Vec<String> = Vec::new();
    let tip = parts
        .tip
        .check(network, true, &mut tip_lines, &mut scratch)?;
    // One set-wide e_hi on a set with addenda (spec §7 *Recovery*).
    let ev = mr_codec::chain::set_evaluator(&cards, 0, shape.index())?;
    let marks = shape.own_wallet().cloned().unwrap_or_default();
    let mark = |s: usize| {
        s.checked_sub(1)
            .and_then(|i| marks.get(i))
            .copied()
            .unwrap_or(OwnMark::Unmarked)
    };
    // Without a slot: slot 0 and each marked row (spec §6).
    let slots: Vec<(usize, bool)> = match parts.slot {
        Some(s) => vec![(s, false)],
        None => std::iter::once((0, false))
            .chain(
                (1..ev.slot_count())
                    .filter(|&s| matches!(mark(s), OwnMark::Marked { .. }))
                    .map(|s| (s, true)),
            )
            .collect(),
    };
    let horizon = card
        .header
        .horizon
        .map_or(guard::DEFAULT_HORIZON_YEARS, u32::from);
    let lead = lead(horizon);
    if let Some(w) = current::floored_lead(
        lead.seconds,
        &lead.text,
        parts.min_lead.seconds,
        &parts.min_lead.text,
    ) {
        scratch.warn(w);
    }
    // On a card that a successor given replaces, no line says to stay on it.
    let retired = mr_codec::chain_text::retired_pair(&ch, &cards);
    let mut answers = Vec::with_capacity(slots.len());
    for (s, own_wallet) in slots {
        let q = Query {
            slot: s,
            tip,
            lead: lead.seconds,
            lead_text: &lead.text,
            min_lead: parts.min_lead.seconds,
            min_lead_text: &parts.min_lead.text,
            min_lead_given: parts.min_lead_given,
            min_lead_days: false,
            beyond_horizon: parts.beyond_horizon,
            horizon_years: horizon,
        };
        let (outcome, facts) = current::answer_with_facts(&ev, &q)?;
        let result = match outcome {
            Outcome::Answer(ans) => {
                let consent = matches!(mark(s), OwnMark::Marked { open_consent: true });
                let migration = match &retired {
                    Some((d, l)) => mr_codec::chain_text::current_retired(d, l),
                    None => current::migration_line(&ev, ans.epoch, s, tip, consent)?,
                };
                let open_row = current::is_open_row(&ev, ans.epoch, s, tip, consent)?;
                // An open row's funds go to slot 0: the lines `address`
                // prints for it follow (errata E53 M-v; spec §7a).
                let migrating = if open_row && retired.is_none() {
                    let strings = common::canonical_card_strings(parts.card);
                    let chain = common::set_peer_strings(&cards, &parts.chain.card);
                    let call = mr_codec::handout::CardCall {
                        strings: &strings,
                        network,
                        min_lead: (parts.min_lead.seconds
                            != crate::current::DEFAULT_MIN_LEAD_SECONDS)
                            .then_some(parts.min_lead.text.as_str()),
                        accept_tip: parts.tip.accept_tip,
                        shape: printed_shape,
                        chain: &chain,
                    };
                    mr_codec::handout::migrating_lines(&ev, ans.epoch, s, tip, &call)?
                        .iter()
                        .map(|l| shape.in_card_seats(l))
                        .collect()
                } else {
                    Vec::new()
                };
                SlotResult::Epoch {
                    epoch: ans.epoch,
                    // The paths named by their card seats.
                    lines: ans.lines.iter().map(|l| shape.in_card_seats(l)).collect(),
                    warnings: ans
                        .warnings
                        .iter()
                        .map(|w| shape.in_card_seats(w))
                        .collect(),
                    boundary: ans.boundary,
                    migration,
                    open_row,
                    migrating,
                }
            }
            Outcome::Refused(text) => SlotResult::Refused { text },
            Outcome::TimeMembersEnded => SlotResult::TimeMembersEnded,
        };
        answers.push(SlotAnswer {
            slot: s,
            own_wallet,
            result,
            facts,
        });
    }
    Ok((
        CurrentAnswer {
            shape: shape.index(),
            epochless: !ev.axis().has_axis(),
            notes: scratch.notes.clone(),
            warnings: scratch.warnings.clone(),
            tip_lines,
            slots: answers,
        },
        horizon,
    ))
}

/// Where a [`LongestLead`] comes from (mr1 §7a step (2), errata E49).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LeadSource {
    /// `current`'s refusal "a lead of at most \<L'\>": L'.
    RefusalAtMost,
    /// The lead achieved of `current`'s cap line, its printed years taken
    /// at 365.25 days and rounded down to whole days.
    CapLine,
    /// `current` met the horizon within the heir's scan and printed no cap
    /// line: the horizon itself.
    Horizon,
}

/// The longest lead `current` offers for a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LongestLead {
    /// The lead in seconds.
    pub seconds: i64,
    /// Which of `current`'s answers gave it.
    pub source: LeadSource,
}

/// [`longest_lead`]'s inputs. No field is secret.
#[derive(Debug, Clone)]
pub struct LongestLeadRequest {
    /// The card's strings (one, or each chunk of a chunked card).
    pub card: Vec<String>,
    /// The other cards of the chain (`--card`).
    pub chain: ChainRequest,
    /// The shape k of a card with two or more shapes (`--shape`; default 0).
    pub shape: Option<usize>,
    /// The tip (`--height`, `--time`, `--accept-tip`).
    pub tip: TipRequest,
    /// The slot S (`--slot`).
    pub slot: usize,
    /// The minimum lead (`--min-lead`).
    pub min_lead: LeadValue,
    /// Whether the caller chose `min_lead` (`--min-lead` typed): a text that
    /// names it then leaves off "(the default)" and offers another value.
    pub min_lead_given: bool,
}

/// The lead mr1 §7a step (2) reruns at, or `None` when `current` offers
/// none: what `mr current --slot S --lead <horizon> --min-lead M` prints,
/// read as errata E49 reads it. The refusal's "a lead of at most \<L'\>"
/// gives L'; a cap line gives its printed years at 365.25 days, rounded
/// down to whole days; an answer with no cap line gives the horizon itself;
/// any other refusal (the slot has ended, or ends within the heir's scan)
/// gives `None`. The answered member's "lead achieved N days" line is not
/// this lead and is never read.
///
/// **Stack**: call on a thread with at least `mr_codec::par::STACK_BYTES` of
/// stack.
///
/// **The minimum lead's "(the default)".** As [`current()`]:
/// `req.min_lead_given` reaches texts only; the lead returned is computed
/// from the caller's `min_lead`.
///
/// A call names its network; this compiles:
///
/// ```no_run
/// use mr_codec::api::{self, ChainRequest, LeadValue, LongestLeadRequest, Network, TipRequest};
/// let req = LongestLeadRequest {
///     card: vec![],
///     chain: ChainRequest::default(),
///     shape: None,
///     tip: TipRequest::default(),
///     slot: 0,
///     min_lead: LeadValue { seconds: 2_592_000, text: "30".into() },
///     min_lead_given: false,
/// };
/// let _ = api::longest_lead(req, Network::Signet);
/// ```
///
/// and the same call without it does not (there is no network-less call):
///
/// ```compile_fail
/// use mr_codec::api::{self, ChainRequest, LeadValue, LongestLeadRequest, Network, TipRequest};
/// let req = LongestLeadRequest {
///     card: vec![],
///     chain: ChainRequest::default(),
///     shape: None,
///     tip: TipRequest::default(),
///     slot: 0,
///     min_lead: LeadValue { seconds: 2_592_000, text: "30".into() },
///     min_lead_given: false,
/// };
/// let _ = api::longest_lead(req);
/// ```
pub fn longest_lead(
    req: LongestLeadRequest,
    network: Network,
) -> Result<Option<LongestLead>, Failure> {
    longest_lead_and_axis(req, network).map(|x| x.0)
}

/// [`longest_lead`], and whether the card has an epoch axis: without one the
/// lead offered is the horizon's, at which a rerun finds the same epoch.
pub(super) fn longest_lead_and_axis(
    req: LongestLeadRequest,
    network: Network,
) -> Result<(Option<LongestLead>, bool), Failure> {
    let parts = CurrentParts {
        card: &req.card,
        chain: &req.chain,
        shape: req.shape,
        tip: req.tip,
        min_lead: &req.min_lead,
        min_lead_given: req.min_lead_given,
        slot: Some(req.slot),
        beyond_horizon: false,
    };
    let horizon_lead = |h: u32| LeadValue {
        seconds: years_seconds(h),
        text: format!("{h}y"),
    };
    let (answer, horizon) = run_current(parts, &horizon_lead, network)?;
    let axis = !answer.epochless;
    let Some(one) = answer.slots.first() else {
        return Ok((None, axis));
    };
    let lead = match (&one.result, one.facts) {
        (
            SlotResult::Refused { .. },
            LeadFacts {
                at_most: Some((seconds, _)),
                ..
            },
        ) => Some(LongestLead {
            seconds,
            source: LeadSource::RefusalAtMost,
        }),
        (SlotResult::Epoch { .. }, LeadFacts { cap: Some(got), .. }) => Some(LongestLead {
            seconds: cap_days(got).saturating_mul(86_400),
            source: LeadSource::CapLine,
        }),
        (SlotResult::Epoch { .. }, _) => Some(LongestLead {
            seconds: years_seconds(horizon),
            source: LeadSource::Horizon,
        }),
        (SlotResult::Refused { .. } | SlotResult::TimeMembersEnded, _) => None,
    };
    Ok((lead, axis))
}

/// `years` in seconds, a year at 365.25 days (`guard::SECONDS_PER_YEAR`).
fn years_seconds(years: u32) -> i64 {
    i64::try_from(i128::from(years) * SECONDS_PER_YEAR).unwrap_or(i64::MAX)
}

/// The whole days of a cap line's lead (errata E49): the tenths of a year
/// the line prints for `got_seconds` (rounded down, as `mr` rounds the
/// years), taken at 365.25 days a year and rounded down. "lead 10.7 years"
/// is 3,908 days; "lead 8.9 years" is 3,250.
fn cap_days(got_seconds: i64) -> i64 {
    let tenths = i128::from(got_seconds).max(0) * 10 / SECONDS_PER_YEAR;
    let days = tenths * 36_525 / 1_000;
    i64::try_from(days).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_days_rounds_down() {
        let year = i64::try_from(SECONDS_PER_YEAR).unwrap();
        // 10.7 years (and anything up to 10.8) prints "10.7": 3,908 days.
        assert_eq!(cap_days(year * 107 / 10), 3_908);
        assert_eq!(cap_days(year * 108 / 10 - 1), 3_908);
        // 8.9 years: 3,250 days (89 × 36.525 = 3,250.725).
        assert_eq!(cap_days(year * 89 / 10), 3_250);
        assert_eq!(cap_days(year * 89 / 10 + 86_399), 3_250);
        // A year is 365.25 days, not 365.24: 100.0 years is 36,525 days.
        assert_eq!(cap_days(year * 100), 36_525);
        assert_eq!(cap_days(0), 0);
        assert_eq!(cap_days(-5), 0);
    }
}
