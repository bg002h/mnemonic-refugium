//! `mr current` (spec §7 `current`): the nearest epoch whose every absolute
//! lock, in slot S, is at least a lead L away, each kind in its own units;
//! its refusals ("no epoch of slot S meets lead L", "this slot ends at …",
//! "this slot ends within the heir's scan"), the e_hi cap (§6), the
//! `older()` paths of the answered member, the 2038 tip (§7) and the I1
//! same-slot migration line (§7a).
//!
//! Every lead is held in seconds; a height lock counts its blocks at 9
//! minutes each (540 s): a lock v blocks after the tip meets a lead of L
//! seconds exactly when v ≥ ⌈L / 540⌉ (spec §7 "converted to blocks at 9
//! minutes per block for height locks"). `--min-lead` is converted the same
//! way here, so `current --lead M --min-lead M` refuses exactly when no
//! epoch meets M (§7a step (1): "one threshold for both"). A height lock at
//! or below the tip is past and meets no lead (E90).

macro_rules! default_lead {
    ($days:literal) => {
        /// Bare days passed to the CLI duration and day parsers.
        pub const DEFAULT_MIN_LEAD_DAYS: &str = stringify!($days);
        /// The same default for deciding whether to print a custom lead.
        pub const DEFAULT_MIN_LEAD_SECONDS: i64 = $days * 86_400;
    };
}
default_lead!(30);

use std::collections::BTreeSet;

use crate::error::Error;
use crate::eval::{Evaluator, Tip};
use crate::guard::{self, MARGIN_BLOCKS, MARGIN_SECONDS, SECONDS_PER_YEAR};
use crate::hot::{blocks_wait_text, days_text};
use crate::paths::{LockKind, LockOrigin};
use crate::tip::{self, DATE_SECONDS_PER_BLOCK, fmt_int};
use crate::tree::AbsKind;
use crate::unlock;

/// The largest time lock (spec §3, §5: `after(n)` with n < 2³¹).
const TIME_MAX: i64 = 0x7FFF_FFFF;

/// Spec §7: a tip past 2038-01-19 on a slot whose member carries a time lock.
pub const TIME_MEMBERS_ENDED: &str = "every time lock of this set is before the tip; the set's time members ended 2038-01-19, §5; move the funds to a new set on new origin paths";

/// Spec §7 `current` on an epoch-less card.
pub const EPOCHLESS: &str = "one epoch (no delta): every slot is at epoch 0";

/// Spec §7 `current`: the fixed start of the refusal when the best lead
/// within e_hi is below `--min-lead` ([`within_scan_refusal`] gives the
/// whole text; journeys r7 J5 N1, spec PR 63 (6)).
pub const ENDS_WITHIN_SCAN: &str =
    "within the heir's scan this slot gives no lead of `--min-lead` ";

/// Spec §7 `current` (spec PR 63 (6); journeys r7 J5 N1): "within the
/// heir's scan this slot gives no lead of `--min-lead` \<M\> (the longest is
/// \<N\>): move to a new set[, or give the `--min-lead` you meant]", the
/// bracket only when `--min-lead` was `given`; \<M\> `min_lead`, the lead in
/// force, with " (the default)" when it was not given, and \<N\> e_hi's lead
/// `got`, both in the unit \<M\> picks (tenths of years from a year up, whole
/// days from a day up, else whole hours), \<M\> rounded up and \<N\> down; \<N\>
/// "none" at 0 or less, and, when it rounds down to 0 in \<M\>'s unit, in the
/// next smaller unit in which it does not (days, then hours), else "less
/// than 1 hour" ("less than 1 day" for `days`; spec PR 67 (12)).
///
/// \<M\> and \<N\> are spelt as `--min-lead` takes them, so either can be
/// given back (JF8 B advice review M-2): `11.0y`, `25d`, `5h` for
/// `current`, and whole days, `3924d`, for `days` (`address` and
/// `member`, whose `--min-lead` takes days only).
pub fn within_scan_refusal(got: i128, min_lead: i128, given: bool, days: bool) -> String {
    const DAY: i128 = 86_400;
    const HOUR: i128 = 3_600;
    let m = min_lead.max(0);
    let ceil = |x: i128, d: i128| (x + d - 1) / d;
    // An <N> above 0 that rounds down to 0 in <M>'s unit is printed in the
    // next smaller unit in which it does not, days then hours (days only in
    // `address` and `member`), and below that "less than 1 hour" ("less
    // than 1 day" there) (spec PR 67 (12), ST-B10: a smaller unit can be
    // given back to `--min-lead`, "less than 0.1 years" cannot).
    let g = got.max(0);
    let smaller = |from_days: bool| -> String {
        if from_days && g / DAY > 0 {
            format!("{}d", g / DAY)
        } else if days {
            "less than 1 day".to_owned()
        } else if g / HOUR > 0 {
            format!("{}h", g / HOUR)
        } else {
            "less than 1 hour".to_owned()
        }
    };
    let (m_text, n_text) = if m >= SECONDS_PER_YEAR && !days {
        let up = ceil(m * 10, SECONDS_PER_YEAR);
        let down = g * 10 / SECONDS_PER_YEAR;
        (
            format!("{}.{}y", up / 10, up % 10),
            if down == 0 {
                smaller(true)
            } else {
                format!("{}.{}y", down / 10, down % 10)
            },
        )
    } else {
        let (unit, suffix) = if m >= DAY || days {
            (DAY, "d")
        } else {
            (HOUR, "h")
        };
        let down = g / unit;
        (
            format!("{}{suffix}", ceil(m, unit)),
            if down == 0 {
                smaller(false)
            } else {
                format!("{down}{suffix}")
            },
        )
    };
    let n_text = if got <= 0 { "none".to_owned() } else { n_text };
    format!(
        "{ENDS_WITHIN_SCAN}{m_text}{} (the longest is {n_text}): move to a new set{}",
        if given { "" } else { " (the default)" },
        if given {
            ", or give the `--min-lead` you meant"
        } else {
            ""
        }
    )
}

/// Spec §6: what `--beyond-horizon` prints when it takes effect.
pub const BEYOND_HORIZON: &str =
    "an heir's default scan will not find this; tell them to use `--horizon` or `--exhaustive`";

/// One `current` question: slot S at a tip, a lead and a minimum lead.
#[derive(Debug, Clone)]
pub struct Query<'a> {
    /// Slot S.
    pub slot: usize,
    /// The tip.
    pub tip: Tip,
    /// The lead L in seconds.
    pub lead: i64,
    /// L as the user wrote it (for the texts).
    pub lead_text: &'a str,
    /// `--min-lead` in seconds.
    pub min_lead: i64,
    /// `--min-lead` as the user wrote it (printed as the longest lead when
    /// the whole days below the longest lead fall under it).
    pub min_lead_text: &'a str,
    /// Whether `--min-lead` was given (the scan refusal's tail and its
    /// "(the default)", [`within_scan_refusal`]).
    pub min_lead_given: bool,
    /// Whether the asking verb's `--min-lead` takes whole days only
    /// (`address`, `member`): the scan refusal spells its leads in days.
    pub min_lead_days: bool,
    /// `--beyond-horizon`.
    pub beyond_horizon: bool,
    /// The card's horizon in years (§3; 10 when the header has none).
    pub horizon_years: u32,
}

/// An answered epoch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The epoch.
    pub epoch: u64,
    /// Lines after the answer (the branch-only note, the e_hi cap, the
    /// `older()` paths).
    pub lines: Vec<String>,
    /// Warnings (a relative path below the lead, the horizon override).
    pub warnings: Vec<String>,
    /// The epoch-move boundary of the answered member (spec §16 item 4), when
    /// it has one.
    pub boundary: Option<Boundary>,
}

/// The epoch-move boundary B_s(e) of a member and the pair of spending paths
/// that gives it (spec §16 item 4; paths numbered from 1 as the kit notes
/// number them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Boundary {
    /// B_s(e), a block height.
    pub height: i64,
    /// The path i of the pair.
    pub path_i: usize,
    /// The path j of the pair.
    pub path_j: usize,
}

/// What `current` finds for one slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// An epoch.
    Answer(Answer),
    /// A refusal, its text.
    Refused(String),
    /// The tip is past 2038 and the slot's member carries a time lock
    /// ([`TIME_MEMBERS_ENDED`]); the other slots are still answered.
    TimeMembersEnded,
}

/// The absolute locks `current` measures at epoch e: every `after()` of
/// member (e, s) but those `open` set (a lock a negative j clamps still
/// counts); `None` when the member has none (the deadline functions then
/// stand in, [`deadline_locks`]).
fn member_locks(ev: &Evaluator, e: u64, s: usize) -> Result<Vec<(AbsKind, i64)>, Error> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for p in ev.member_paths(e, s)? {
        for l in &p.locks {
            if l.origin == LockOrigin::Open || !seen.insert(l.node) {
                continue;
            }
            match l.kind {
                LockKind::Height => out.push((AbsKind::Height, l.value)),
                LockKind::Time => out.push((AbsKind::Time, l.value)),
                LockKind::Blocks | LockKind::Seconds => {}
            }
        }
    }
    Ok(out)
}

/// `D_k(e)` of every kind whose value is within its range (spec §7: "only
/// kinds whose `D_k(e)` is in range count, §5").
fn deadline_locks(ev: &Evaluator, e: u64) -> Vec<(AbsKind, i64)> {
    [AbsKind::Height, AbsKind::Time]
        .into_iter()
        .filter_map(|k| ev.deadline(k, e).filter(|d| k.in_range(*d)).map(|d| (k, d)))
        .collect()
}

/// Whether slot s has an absolute lock `current` measures (else it measures
/// the deadline functions and "changes only the branch"). Whether a path
/// carries a lock does not depend on the epoch.
fn has_moving_lock(ev: &Evaluator, s: usize) -> Result<bool, Error> {
    Ok(ev.shape_paths(s)?.iter().any(|p| {
        p.locks
            .iter()
            .any(|l| l.kind.is_absolute() && l.origin != LockOrigin::Open)
    }))
}

/// A lock's lead from the tip in seconds (a block at 540 s).
fn lead_of(kind: AbsKind, v: i64, tip: Tip) -> i128 {
    match kind {
        AbsKind::Height => {
            // A height lock at or below the tip is past (E90): it meets no
            // lead, 0 included.
            let b = i128::from(v) - i128::from(tip.height);
            b * i128::from(DATE_SECONDS_PER_BLOCK) - i128::from(b <= 0)
        }
        AbsKind::Time => i128::from(v) - i128::from(tip.time),
    }
}

struct Slot<'a> {
    ev: &'a Evaluator,
    s: usize,
    tip: Tip,
    moving: bool,
}

impl Slot<'_> {
    fn locks(&self, e: u64) -> Result<Vec<(AbsKind, i64)>, Error> {
        if self.moving {
            member_locks(self.ev, e, self.s)
        } else {
            Ok(deadline_locks(self.ev, e))
        }
    }

    /// The lead member (e, s) achieves: its nearest measured lock's, in
    /// seconds. Non-decreasing in e (every lock value is, §5; a kind that
    /// leaves its range only drops out of the minimum).
    fn lead(&self, e: u64) -> Result<i128, Error> {
        Ok(self
            .locks(e)?
            .iter()
            .map(|&(k, v)| lead_of(k, v, self.tip))
            .min()
            .unwrap_or(i128::MAX))
    }

    /// The nearest measured lock of member (e, s), for its date.
    fn nearest(&self, e: u64) -> Result<Option<(AbsKind, i64)>, Error> {
        Ok(self
            .locks(e)?
            .into_iter()
            .min_by_key(|&(k, v)| lead_of(k, v, self.tip)))
    }

    /// The first epoch in 0 ..= last whose lead is at least `lead`.
    fn first(&self, last: u64, lead: i128) -> Result<Option<u64>, Error> {
        if self.lead(last)? < lead {
            return Ok(None);
        }
        let (mut lo, mut hi) = (0u64, last);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.lead(mid)? >= lead {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        Ok(Some(lo))
    }
}

/// e_hi at the tip less 180 days (spec §6 "Members beyond the heir's default
/// scan"), as the horizon guardrail computes it.
fn e_hi_less(ev: &Evaluator, tip: Tip, horizon_years: u32) -> u64 {
    let less = Tip {
        height: tip.height.saturating_sub(MARGIN_BLOCKS as i64),
        time: tip.time.saturating_sub(MARGIN_SECONDS as i64),
    };
    guard::e_hi(ev, less, horizon_years)
}

/// Years in tenths, rounded down: "10.7".
fn years_down(seconds: i128) -> String {
    let tenths = seconds.max(0) * 10 / SECONDS_PER_YEAR;
    format!("{}.{}", fmt_int(tenths / 10), tenths % 10)
}

fn days_count(seconds: i128) -> String {
    let d = seconds.max(0) / 86_400;
    if d == 1 {
        "1 day".to_owned()
    } else {
        format!("{} days", fmt_int(d))
    }
}

/// What [`answer`] knew about the lead and printed only as text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LeadFacts {
    /// The refusal's "a lead of at most \<L'\> … reaches epoch \<E\>":
    /// (L' in seconds, E).
    pub at_most: Option<(i64, u64)>,
    /// The cap line's lead achieved, in seconds, before it is rounded to
    /// tenths of a year for printing.
    pub cap: Option<i64>,
}

/// [`answer`], with the lead facts of the same run. A value that does not
/// fit `i64` saturates.
pub fn answer_with_facts(ev: &Evaluator, q: &Query<'_>) -> Result<(Outcome, LeadFacts), Error> {
    let mut facts = LeadFacts::default();
    let outcome = answer_into(ev, q, &mut facts)?;
    Ok((outcome, facts))
}

/// A lead in seconds as [`LeadFacts`] holds it: saturating at `i64`'s ends.
fn fact_seconds(seconds: i128) -> i64 {
    i64::try_from(seconds).unwrap_or(if seconds < 0 { i64::MIN } else { i64::MAX })
}

/// `current` for one slot (spec §7 `current`). Refuses (as an error) a slot
/// outside the table or one whose row leaves no path; answers every other
/// case with an [`Outcome`].
pub fn answer(ev: &Evaluator, q: &Query<'_>) -> Result<Outcome, Error> {
    answer_with_facts(ev, q).map(|x| x.0)
}

/// The search of [`answer`], writing the lead facts it finds to `facts`.
fn answer_into(ev: &Evaluator, q: &Query<'_>, facts: &mut LeadFacts) -> Result<Outcome, Error> {
    let s = q.slot;
    if s >= ev.slot_count() {
        return Err(Error::SlotOutOfRange {
            slot: s,
            slots: ev.slot_count(),
        });
    }
    if let Some(e) = ev.slot_refusal(s) {
        return Err(e.clone());
    }
    if !ev.axis().has_axis() {
        let mut a = Answer {
            epoch: 0,
            lines: Vec::new(),
            warnings: Vec::new(),
            boundary: None,
        };
        boundary_part(ev, 0, q, &mut a)?;
        older_lines(ev, 0, q, &mut a)?;
        return Ok(Outcome::Answer(a));
    }
    let Some(last) = ev.last_valid_epoch(s) else {
        return Err(Error::InvalidMember { epoch: 0, slot: s });
    };
    let slot = Slot {
        ev,
        s,
        tip: q.tip,
        moving: has_moving_lock(ev, s)?,
    };
    if q.tip.time > TIME_MAX && slot.locks(0)?.iter().any(|(k, _)| *k == AbsKind::Time) {
        return Ok(Outcome::TimeMembersEnded);
    }
    let hi = e_hi_less(ev, q.tip, q.horizon_years);
    let top = if q.beyond_horizon { last } else { last.min(hi) };
    // `current` never offers a lead below `--min-lead` (spec §7 L816, r32
    // N-3): a smaller `--lead` searches at the minimum, so the answer is an
    // epoch `address` hands out at the same `--min-lead` (errata E51 item 7;
    // the CLI warns, [`floored_lead`]).
    let (lead, lead_text) = if q.lead < q.min_lead {
        (i128::from(q.min_lead), q.min_lead_text)
    } else {
        (i128::from(q.lead), q.lead_text)
    };
    let min_lead = i128::from(q.min_lead);
    let mut a = Answer {
        epoch: 0,
        lines: Vec::new(),
        warnings: Vec::new(),
        boundary: None,
    };
    match slot.first(last, lead)? {
        Some(e) if e <= top => {
            a.epoch = e;
            if e > hi {
                a.warnings.push(BEYOND_HORIZON.to_owned());
            }
        }
        Some(_) => {
            // Beyond e_hi, without the override: e_hi, if it still gives
            // the minimum lead.
            let got = slot.lead(top)?;
            if got < min_lead {
                return Ok(Outcome::Refused(within_scan_refusal(
                    got,
                    min_lead,
                    q.min_lead_given,
                    q.min_lead_days,
                )));
            }
            a.epoch = top;
            facts.cap = Some(fact_seconds(got));
            a.lines.push(format!(
                "lead {} years: the most the heir's default scan covers",
                years_down(got)
            ));
        }
        None => {
            if slot.lead(last)? < min_lead {
                let date = match slot.nearest(last)? {
                    Some((AbsKind::Height, v)) if v > q.tip.height => format!(
                        "block {} ({})",
                        fmt_int(i128::from(v)),
                        tip::band_text(i128::from(v), q.tip)
                    ),
                    Some((AbsKind::Height, v)) => tip::height_date(v, q.tip),
                    Some((AbsKind::Time, v)) => tip::format_date(v),
                    None => "an unknown date".to_owned(),
                };
                return Ok(Outcome::Refused(format!(
                    "this slot ends at {date}; move to a new set on new origin paths, §4"
                )));
            }
            let got = slot.lead(top)?;
            if got < min_lead {
                return Ok(Outcome::Refused(within_scan_refusal(
                    got,
                    min_lead,
                    q.min_lead_given,
                    q.min_lead_days,
                )));
            }
            // On a slot valid past e_hi (E_s > e_hi), without the
            // override, a lead no epoch meets is answered at e_hi with the
            // cap line, as a lead met only past e_hi is (spec §7 `current`,
            // PR 49 (7), journeys r5 J5 N3, PR 52 Q1); under
            // `--beyond-horizon`, or on a slot that ends at or before e_hi
            // (E_s ≤ e_hi), the refusal below stands: e_hi is capped at the
            // set's last valid epoch, so there the slot's end, not the
            // scan, limits the lead.
            if !q.beyond_horizon && last > hi {
                a.epoch = top;
                facts.cap = Some(fact_seconds(got));
                a.lines.push(format!(
                    "lead {} years: the most the heir's default scan covers",
                    years_down(got)
                ));
            } else {
                // The longest lead in whole days, never below the minimum: when
                // those days fall under a `--min-lead` that is not whole days,
                // the minimum itself, as given (review M11 n-1; E45).
                let days = got / 86_400 * 86_400;
                let (lead, text) = if days >= min_lead {
                    (days, days_count(days))
                } else {
                    (min_lead, lead_unit(q.min_lead_text))
                };
                let e = slot.first(top, lead)?.unwrap_or(top);
                facts.at_most = Some((fact_seconds(lead), e));
                return Ok(Outcome::Refused(format!(
                    "no epoch of slot {s} meets lead {}; a lead of at most {text} still \
                 reaches epoch {e}",
                    lead_unit(lead_text),
                )));
            }
        }
    }
    if !slot.moving {
        a.lines.push(format!(
            "slot {s}: its member has no absolute lock an epoch moves, so the deadline functions \
             D_k(e) are measured; the epoch then changes only the branch"
        ));
    }
    // The answered member's nearest lock and the lead it gives (errata E52
    // R2-S3; J1 #15): the answer used to print the epoch alone.
    if let Some((kind, v)) = slot.nearest(a.epoch)? {
        // The date band for a height above the tip (W-14 stage 2); a height
        // the tip has reached and a time keep their one date.
        let (what, date) = match kind {
            AbsKind::Height if v > q.tip.height => ("height", tip::band_text(i128::from(v), q.tip)),
            AbsKind::Height => ("height", format!("≈ {}", tip::height_date(v, q.tip))),
            AbsKind::Time => ("time", format!("≈ {}", tip::format_date(v))),
        };
        // A row no lock of which moves with the epoch has no deadline of
        // its own: the figure is the template's (errata E53 M-u; J1 N3).
        let head = if slot.moving {
            format!("slot {s} at epoch {}: deadline {what}", a.epoch)
        } else {
            format!(
                "slot {s} at epoch {}: the template's deadline D(e) is {what}",
                a.epoch
            )
        };
        let since = if slot.moving {
            ""
        } else {
            ", since no lock of this row moves with the epoch"
        };
        a.lines.insert(
            0,
            format!(
                "{head} {} ({date}){since}; lead achieved {}",
                fmt_int(i128::from(v)),
                days_count(lead_of(kind, v, q.tip))
            ),
        );
    }
    boundary_part(ev, a.epoch, q, &mut a)?;
    older_lines(ev, a.epoch, q, &mut a)?;
    Ok(Outcome::Answer(a))
}

/// The warning when `--lead` is below `--min-lead`, which `current` then
/// searches at (spec §7 L816 "never offers a lead below it"; errata E51
/// item 7); `None` otherwise.
pub fn floored_lead(
    lead: i64,
    lead_text: &str,
    min_lead: i64,
    min_lead_text: &str,
) -> Option<String> {
    (lead < min_lead).then(|| {
        format!(
            "--lead {lead_text} is below --min-lead {min_lead_text}: the lead used is \
             {min_lead_text}, since `current` never offers a lead below --min-lead (§7)"
        )
    })
}

/// Per `older()` path of member (e, S): "path \<keys\> opens about N days
/// after each deposit confirms: spend or refresh each UTXO before then
/// (§7a)", and, when its exact wait is below the lead, the warning (spec §7
/// `current`, r43 M-1, r44 N-4). The card records no roles, so every such
/// path is marked "if this is an heir's path".
fn older_lines(ev: &Evaluator, e: u64, q: &Query<'_>, a: &mut Answer) -> Result<(), Error> {
    for (p, quorum) in ev.member_key_sets(e, q.slot)? {
        // The lock that sets the wait: the largest; a block `older()` wins a
        // tie with a time lock (spec §17 item 2). `blocks` is its count when
        // it is block-based.
        let set = p
            .locks
            .iter()
            .filter_map(|l| match l.kind {
                LockKind::Blocks => Some((
                    i128::from(l.value) * i128::from(DATE_SECONDS_PER_BLOCK),
                    Some(i128::from(l.value)),
                )),
                LockKind::Seconds => Some((i128::from(l.value) * 512, None)),
                LockKind::Height | LockKind::Time => None,
            })
            .max_by_key(|&(w, b)| (w, b.is_some()));
        let Some((wait, blocks)) = set else { continue };
        let keys = quorum.path_text(&p);
        let short = wait < 3_600;
        let n = match blocks {
            Some(b) => blocks_wait_text(b),
            None => days_text(wait),
        };
        a.lines.push(match blocks {
            Some(_) => format!(
                "path {keys} opens {n} after each deposit confirms: spend or refresh each UTXO \
                 before then (§7a)"
            ),
            None if short => format!(
                "path {keys} opens less than 1 hour after each deposit confirms: spend or refresh \
                 each UTXO before then (§7a)"
            ),
            None => format!(
                "path {keys} opens about {n} after each deposit confirms: spend or refresh each \
                 UTXO before then (§7a)"
            ),
        });
        // The lead `current` used: `--lead`, floored at `--min-lead` (errata
        // E51 item 7, review r1-N-1).
        let (lead, lead_text) = if q.lead < q.min_lead {
            (q.min_lead, q.min_lead_text)
        } else {
            (q.lead, q.lead_text)
        };
        if wait < i128::from(lead) {
            let advice = if short {
                "at once".to_owned()
            } else {
                format!("within {n}")
            };
            let opens = if short && blocks.is_none() {
                "less than 1 hour".to_owned()
            } else {
                n.clone()
            };
            a.warnings.push(format!(
                "if this is an heir's path: at slot {}, path {keys} opens {opens} after each \
                 deposit, before your lead of {}: use a to-deadline row (§10) or refresh each UTXO \
                 {advice}",
                q.slot,
                lead_unit(lead_text)
            ));
        }
    }
    Ok(())
}

/// A lead as `--lead` was typed, with its unit: a bare number is days
/// (journey r4 J2 F5), printed "400 days"; a lead with a unit is unchanged.
fn lead_unit(text: &str) -> String {
    match text.parse::<u64>() {
        Ok(1) => "1 day".to_owned(),
        Ok(n) => format!("{n} days"),
        Err(_) => text.to_owned(),
    }
}

/// Whether slot `s` is an open row at epoch `e` and the tip: not slot 0,
/// not marked with its open-consent bit, and found open by the open test
/// ([`migration_line`]'s first case; errata E53 Minors review r1, nit 4: a
/// structural test for the caller, not a match on the line's text).
pub fn is_open_row(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    consent: bool,
) -> Result<bool, Error> {
    Ok(s != 0 && !consent && !guard::open_at_tip(ev, e, s, tip)?.is_empty())
}

/// The I1 migration line of an answered slot (spec §7a, owner ruling
/// 2026-09-28): every row's funds move to the same slot of the new epoch,
/// and only an **open** row's to slot 0; an open row is one the open test
/// finds open at the tip without an open-consent bit (`consent`: the row is
/// marked with its consent bit set).
pub fn migration_line(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    consent: bool,
) -> Result<String, Error> {
    if is_open_row(ev, e, s, tip, consent)? {
        // Past slot 0's last valid epoch E_0 no slot 0 is left to migrate
        // to (spec PR 64 item (7), §7 `current`; review r247 M-2, r248
        // N-1): `address --slot 0` is invalid there.
        if ev.last_valid_epoch(0).is_some_and(|e0| e > e0) {
            return Ok(format!(
                "slot {s} is an open row at epoch {e}, and slot 0 has no member here: move this row's funds to a new set (§7a 'Moving to a new set')"
            ));
        }
        return Ok(format!(
            "slot {s} is an open row at epoch {e}: its funds migrate to slot 0 (§7a)"
        ));
    }
    // Epoch 0 (every answer on an epoch-less card) is the first: nothing
    // older migrates to it (errata E51 "fix-list Minors and Nits", journeys
    // J2 F16, J3 F14, J5 F10).
    if e == 0 {
        return Ok(format!(
            "epoch 0 is the card's first: funds at slot {s} have no older epoch to migrate from; \
             every row keeps its slot, and only an open row's funds go to slot 0 (§7a)"
        ));
    }
    Ok(format!(
        "funds at slot {s} migrate to slot {s} of epoch {e}; every row keeps its slot, and only \
         an open row's funds go to slot 0 (§7a)"
    ))
}

/// Item 5's warning for an answered slot whose epoch has passed its boundary
/// (spec §16 item 5): `key_j` and `key_i` are the paths' keys (`@3`), `next`
/// the later epoch e' to pass to `mr address`, when there is one.
pub(crate) fn boundary_warning(
    slot: usize,
    epoch: u64,
    height: i64,
    key_j: &str,
    key_i: &str,
    next: Option<u64>,
) -> String {
    let mut t = format!(
        "if path {key_j} is an heir's: at slot {slot}, epoch {epoch} passed its boundary at block {}: \
         a coin deposited now opens path {key_i} no earlier than path {key_j}'s after() date",
        fmt_int(i128::from(height))
    );
    if let Some(e) = next {
        t.push_str(&format!(
            "; to keep path {key_i} first, pass `--epoch {e}` to `mr address`"
        ));
    }
    t
}

/// Item 4 and item 5 for the answered member (e, s): its typed boundary and,
/// when the tip has reached it, the warning (spec §16; `current` is given no
/// heir seats, so j is any path with a height `after()`).
fn boundary_part(ev: &Evaluator, e: u64, q: &Query<'_>, a: &mut Answer) -> Result<(), Error> {
    let paths = ev.member_key_sets(e, q.slot)?;
    let f: Vec<unlock::Facts> = paths.iter().map(|(p, _)| unlock::facts(p)).collect();
    let Some(b) = unlock::boundary(&f, |_| true) else {
        return Ok(());
    };
    a.boundary = Some(Boundary {
        height: b.value,
        path_i: b.i + 1,
        path_j: b.j + 1,
    });
    if b.value > q.tip.height {
        return Ok(());
    }
    // e': the smallest later epoch of the slot, up to its last valid epoch
    // and e_hi at the tip, whose boundary the tip has not reached.
    let mut next = None;
    if let Some(last) = ev.last_valid_epoch(q.slot) {
        let top = last.min(guard::e_hi(ev, q.tip, q.horizon_years));
        for e2 in e.saturating_add(1)..=top {
            let Ok(p2) = ev.member_paths(e2, q.slot) else {
                break;
            };
            let f2: Vec<unlock::Facts> = p2.iter().map(unlock::facts).collect();
            if unlock::boundary(&f2, |_| true).is_none_or(|n| n.value > q.tip.height) {
                next = Some(e2);
                break;
            }
        }
    }
    let name = |x: usize| paths[x].1.path_text(&paths[x].0);
    a.warnings.push(boundary_warning(
        q.slot,
        e,
        b.value,
        &name(b.j),
        &name(b.i),
        next,
    ));
    Ok(())
}

#[cfg(test)]
mod w14s2s2_tests {
    use super::*;

    #[test]
    fn w14s2s2_plan_current_no_remedy_form() {
        let got = boundary_warning(0, 0, 371_180, "@3", "@2", None);
        assert_eq!(
            got,
            "if path @3 is an heir's: at slot 0, epoch 0 passed its boundary at block 371,180: \
             a coin deposited now opens path @2 no earlier than path @3's after() date"
        );
    }
}
