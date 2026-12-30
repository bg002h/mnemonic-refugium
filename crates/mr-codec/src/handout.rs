//! What the hand-out verbs (`member`, `address`) check and print before they
//! emit a member (spec §6, §7 `member` and `address`, §7a; plan M11).
//!
//! The guardrails themselves are [`crate::guard`]'s verdicts; this module
//! runs the hand-out set of them in the spec's order, the **open** test
//! first (§7 `address`: "prints them all, the **open** refusal first"), and
//! keeps the texts the two verbs share. Texts are *defaults* except where
//! the spec quotes them.

use std::collections::BTreeSet;

use crate::eval::{Evaluator, Lead, Tip};
use crate::guard::{self, Guard, Outcome, Verdict};
use crate::header::{ChildLength, OwnMark, letter_char};
use crate::hot::{blocks_wait_text, days_text};
use crate::paths::{
    CardSeatMap, LockKind, LockOrigin, Rate, axis_of, lock_opening, opening, tip_on,
    within_threshold,
};
use crate::seating::HotEntry;
use crate::{Error, Network, tip};

/// The consents a hand-out run was given (spec §6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Consents {
    /// `--open-slot`.
    pub open_slot: bool,
    /// `--accept-clamped`.
    pub accept_clamped: bool,
    /// `--reorder-slot`.
    pub reorder_slot: bool,
    /// `--lockup-slot`.
    pub lockup_slot: bool,
    /// `--lockup-no-window`.
    pub lockup_no_window: bool,
    /// `--accept-deadline`.
    pub accept_deadline: bool,
    /// `--beyond-horizon`.
    pub beyond_horizon: bool,
}

/// What the hand-out checks found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checks {
    /// Lines for the output (each passing verdict's prints).
    pub lines: Vec<String>,
    /// Warnings.
    pub warnings: Vec<String>,
    /// Refusals, the open one first ([`Error::Guardrail`]).
    pub refusals: Vec<Error>,
}

impl Checks {
    /// Every refusal's text, the open one first, or `None` when nothing
    /// refused.
    pub fn refusal(&self) -> Option<String> {
        if self.refusals.is_empty() {
            return None;
        }
        Some(
            self.refusals
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }
}

/// The hand-out guardrails of member (e, s) at `tip` (spec §6), in order:
/// open, clamped, reorder, lock-up (and its window), deadline, horizon.
///
/// `mark` is slot s's own-wallet mark. With `for_spend` (`member
/// --for-spend`, spec §6) the open test still refuses without
/// `--open-slot`, and every other guardrail is skipped: what it would have
/// refused is printed as a warning.
#[allow(clippy::too_many_arguments)]
pub fn checks(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    lead: Lead,
    horizon_years: u32,
    mark: OwnMark,
    consents: &Consents,
    for_spend: bool,
    shape: Option<usize>,
) -> Result<Checks, Error> {
    let mut out = Checks::default();
    let consented_open = mark == (OwnMark::Marked { open_consent: true });
    let marked = matches!(mark, OwnMark::Marked { .. });

    let mut open = guard::open_handout(ev, e, s, tip, mark)?;
    // The refusal's reason is a hand-out's; a spend from this member needs
    // the same consent, which nothing in the heir's file says (journeys r8
    // R8-24).
    if for_spend && open.refuses() {
        open.refusal_only.push(OPEN_SPEND_NOTE.to_owned());
    }
    // Whether the open test refuses this member in this run (its refusal,
    // printed first, then names `--open-slot`).
    let open_refused = open.refuses() && !consents.open_slot;
    take(&mut out, open, consents.open_slot, false);

    let clamped = guard::clamped_verdict(ev, e, s)?;
    take(&mut out, clamped, consents.accept_clamped, for_spend);

    if s > 0 {
        let reorder = guard::reorder_handout(ev, e, s, tip, lead, marked)?;
        take(&mut out, reorder, consents.reorder_slot, for_spend);
    }

    if guard::is_lockup(ev, s)? {
        let mut lines = vec![format!(
            "slot {s} is a lock-up: no path spends without a lock, while slot 0 has one"
        )];
        lines.extend(guard::opening_lines(ev, e, s, tip)?);
        let v = Verdict::new(Guard::Lockup, Outcome::Refuse, lines);
        take(&mut out, v, consents.lockup_slot, for_spend);
        let short = guard::lockup_window(ev, e, s, tip, lead)?;
        let v = if short.is_empty() {
            let lines = window_closes(ev, e, s, tip, lead)?
                .map(|d| vec![format!("deposit before {d} or the window closes")])
                .unwrap_or_default();
            Verdict::new(Guard::LockupWindow, Outcome::Pass, lines)
        } else {
            let lines = short
                .iter()
                .map(|w| {
                    format!(
                        "slot {s}, epoch {e}: the {} path does not open --min-lead before the {} \
                         path for a deposit at the tip",
                        crate::paths::keys_text(&w.earliest),
                        crate::paths::keys_text(&w.other)
                    )
                })
                .collect();
            Verdict::new(Guard::LockupWindow, Outcome::Refuse, lines)
        };
        take(&mut out, v, consents.lockup_no_window, for_spend);
    }

    let mut deadline =
        guard::deadline_verdict(ev, e, s, tip, lead, consents.open_slot || consented_open)?;
    // A hand-out refused for its deadline names the verb that spends from
    // the member (errata E51 "fix-list Minors and Nits"; journey J3 F5).
    if deadline.refuses() && !for_spend && !consents.accept_deadline {
        deadline.lines.push(deadline_spend(shape));
    }
    // A refusal of only locks that `open` set (the same check with them
    // excluded passes) is lifted by `--open-slot`, which the open test may
    // already demand: it does not also demand `--accept-deadline` (errata
    // E52 R2-24; spec §6). Its note, just before the spend line, is picked
    // by the open test's verdict, and it names "override: --open-slot"
    // itself only when the open test did not refuse the member, whose
    // refusal otherwise names the flag (spec PR 54, build readings of PRs
    // 51 and 52, item 5).
    let open_consent = consents.open_slot || consented_open;
    if deadline.refuses()
        && !open_consent
        && !consents.accept_deadline
        && !for_spend
        && !guard::deadline_verdict(ev, e, s, tip, lead, true)?.refuses()
    {
        let mut v = deadline;
        let note = if open_refused {
            OPEN_LOCK_NOTE
        } else {
            OPEN_LOCK_NOTE_PASSED
        };
        v.lines.insert(v.lines.len() - 1, note.to_owned());
        let mut text = format!("{}\nwhy: {}", v.lines.join("\n"), v.guard.why());
        if !open_refused {
            text.push_str("\noverride: --open-slot");
        }
        out.refusals.push(Error::Guardrail {
            guard: v.guard.name(),
            flag: "--open-slot",
            text,
        });
    } else {
        take(&mut out, deadline, consents.accept_deadline, for_spend);
    }

    let horizon = guard::beyond_horizon_verdict(ev, e, tip, horizon_years);
    take(&mut out, horizon, consents.beyond_horizon, for_spend);
    Ok(out)
}

/// The line a deadline refusal of only locks that `open` set adds when the
/// open test refused the member (spec §6).
pub const OPEN_LOCK_NOTE: &str = "(the open row's lock: `--open-slot` lifts this too)";

/// The line such a refusal adds when the open test passed the member (spec
/// §6; spec PR 54, build readings of PRs 51 and 52, item 5).
pub const OPEN_LOCK_NOTE_PASSED: &str = "(a lock that `open` set: `--open-slot` lifts this)";

/// The line `member --for-spend`'s open refusal adds (journeys r8 R8-24): the
/// consent `--open-slot` covers a spend from the member too.
pub const OPEN_SPEND_NOTE: &str =
    "to spend this member's funds, add `--open-slot` (its consent covers a spend)";

/// The line a hand-out refused for its deadline adds: spending is
/// `member --for-spend`'s.
pub const DEADLINE_SPEND: &str = "to spend from this member rather than hand it out, run `mr member` with `--for-spend`, which skips this guardrail";

/// [`DEADLINE_SPEND`] for a member of shape `shape` of a card with two or
/// more shapes (plan D9 (a), RA5-M4): the run it names takes the shape.
pub fn deadline_spend(shape: Option<usize>) -> String {
    match shape {
        None => DEADLINE_SPEND.to_owned(),
        Some(k) => format!(
            "to spend from this member rather than hand it out, run `mr member` with `--for-spend` and `--shape {k}`, which skips this guardrail"
        ),
    }
}

/// What a hand-out refused for its deadline adds: how to find the epoch to
/// hand out (errata E54 R4-22; journey J5 M4), the `mr current` run of
/// slot `slot`; `None` when no refusal is the deadline's. An open row's own
/// lock refusal (`--open-slot` lifts it) is not one: `mr current` answers the
/// same refused epoch there (errata E55 R5-13; journey J5 M1). When no epoch
/// of the slot is receivable any more, `mr current` refuses the slot too: the
/// line is then `current`'s own ended-slot text, not a pointer to it (errata
/// E56 R6-11; journey J5 M1), found by asking `current` at the minimum lead
/// `lead`.
#[allow(clippy::too_many_arguments)]
pub fn deadline_current_line(
    refusals: &[Error],
    call: &CardCall<'_>,
    tip: Tip,
    slot: usize,
    ev: &Evaluator,
    lead: Lead,
    horizon_years: u32,
    min_lead_given: bool,
) -> Option<String> {
    let deadline = refusals.iter().any(|f| {
        matches!(
            f,
            Error::Guardrail {
                guard: "deadline",
                flag,
                ..
            } if *flag != "--open-slot"
        )
    });
    if !deadline {
        return None;
    }
    let q = crate::current::Query {
        slot,
        tip,
        lead: lead.seconds,
        lead_text: "the minimum lead",
        min_lead: lead.seconds,
        min_lead_text: "the minimum lead",
        min_lead_given,
        min_lead_days: true,
        beyond_horizon: false,
        horizon_years,
    };
    let ended = match crate::current::answer(ev, &q) {
        Ok(crate::current::Outcome::TimeMembersEnded) => {
            Some(crate::current::TIME_MEMBERS_ENDED.to_owned())
        }
        Ok(crate::current::Outcome::Refused(t))
            if t.starts_with("this slot ends")
                || t.starts_with(crate::current::ENDS_WITHIN_SCAN) =>
        {
            Some(t)
        }
        _ => None,
    };
    Some(match ended {
        // "`mr current` offers no epoch …" (spec §7 `current`, spec PR 67
        // (11), ST-B9): `current` measures leads at 540 s a block and the
        // deadline guardrail at 600 s, so "can be handed out" was false.
        Some(t) => format!("`mr current` offers no epoch of slot {slot}: {t}"),
        None => format!(
            "to hand out a member of this slot, take its epoch from {}",
            current_command(call, tip, slot)
        ),
    })
}

/// Files one verdict: a refusal without its flag (and, with `skip`, any
/// refusal, which is printed as what it would have refused), a warning, or
/// lines to print.
fn take(out: &mut Checks, v: Verdict, flag: bool, skip: bool) {
    if skip && v.refuses() {
        if !flag {
            out.warnings.push(format!(
                "--for-spend skips the {} guardrail, which would refuse here: {}",
                v.guard.name(),
                v.lines.join("; ")
            ));
        }
        return;
    }
    match v.apply(flag) {
        Err(e) => out.refusals.push(e),
        Ok(lines) if v.outcome == Outcome::Warn || (v.refuses() && flag) => {
            out.warnings.extend(lines)
        }
        Ok(lines) => out.lines.extend(lines),
    }
}

/// The latest deposit date at which the lock-up window of member (e, s)
/// still holds for a deposit at the tip: the first later deposit that
/// closes it, found a week of blocks at a time and then to the block (a
/// later deposit moves the tip 600 s a block; the date at 9 minutes a
/// block, so it errs early). `None` when no deposit within 20 years closes
/// it. The window is not monotone in the deposit (past a deadline the
/// heirs' path opens at once and is the earliest), so it is scanned, not
/// bisected over the whole range.
fn window_closes(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    lead: Lead,
) -> Result<Option<String>, Error> {
    let at = |b: i64| Tip {
        height: tip.height.saturating_add(b),
        time: tip.time.saturating_add(b.saturating_mul(600)),
    };
    let closed = |b: i64| -> Result<bool, Error> {
        Ok(!guard::lockup_window(ev, e, s, at(b), lead)?.is_empty())
    };
    const STEP: i64 = 1_008;
    const LIMIT: i64 = 20 * 58_440;
    let mut lo = 0i64;
    let mut hi = None;
    let mut b = STEP;
    while b <= LIMIT {
        if closed(b)? {
            hi = Some(b);
            break;
        }
        lo = b;
        b += STEP;
    }
    let Some(mut hi) = hi else {
        return Ok(None);
    };
    // closed(lo) is false, closed(hi) true: the first closing block.
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if closed(mid)? {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let block = tip.height.saturating_add(hi);
    Ok(Some(format!(
        "block {} ({})",
        tip::fmt_int(i128::from(block)),
        tip::band_text(i128::from(block), tip)
    )))
}

/// "key @i alone spends <now|after N days|after N hours|after less than 1
/// hour>" (spec §7 `member`, §5c): one line per seat whose {@i}, by §6's
/// counting reading, satisfies member (e, s) within the short-delay
/// threshold of a deposit at the tip (one-sided, at 660 s a block, closed,
/// errata E31) earlier than no key at all does; N at 540 s a block, rounded
/// down (errata E33).
pub fn single_key_lines(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    map: &CardSeatMap,
) -> Result<Vec<String>, Error> {
    single_key_lines_of(ev, e, s, tip, None, map)
}

/// [`single_key_lines`] for the seats of `only` alone (`None`: every
/// seat): `member --for-spend` names only a key the run signs with
/// ([`signers`]; errata E51 item 15). `ev` counts in the shape's own `@j`;
/// `map` is the shape's ([`crate::card::CardShape::card_seat_map`]), and
/// `only` and every seat printed are card seats (J3 Build impact (13):
/// compare in card seats, call the evaluator in its own seats, print card
/// seats).
pub fn single_key_lines_of(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    only: Option<&BTreeSet<u8>>,
    map: &CardSeatMap,
) -> Result<Vec<String>, Error> {
    let slow = ev.member_count(e, s, Rate::Slow, tip)?;
    let fast = ev.member_count(e, s, Rate::Fast, tip)?;
    let none = BTreeSet::new();
    let open = slow.value(&none);
    let tr = matches!(ev.walk().root.body, crate::tree::EBody::Tr { .. });
    let mut out = Vec::new();
    for j in slow.seats() {
        // `j` is the shape's own seat, which the counts read; `x` its card
        // seat, which `only` holds and the line prints.
        let x = map.to_card(j);
        if only.is_some_and(|o| !o.contains(&x)) {
            continue;
        }
        let alone = BTreeSet::from([j]);
        let v = slow.value(&alone);
        let below_empty = match (v, open) {
            (Some(v), Some(o)) => v < o,
            (Some(_), None) => true,
            (None, _) => false,
        };
        if !below_empty || !within_threshold(v, Rate::Slow) {
            continue;
        }
        let reading = fast.reading(&alone);
        let when = match reading.wait {
            Some(w) if v.unwrap_or(0) > 0 && w > 0 => {
                format!("after {}", crate::hot::reading_wait_text(&reading, w, tip))
            }
            _ => "now".to_owned(),
        };
        // On a `tr` card the policy's key numbers are not the card's seat
        // numbers (journey r4 J1 N-d); the map is `member --as policy`'s
        // (journeys r7 J1 N-6).
        // A `--for-spend` run names its own run, `--as policy` added: the
        // hand-out run `mr member --as policy` refuses the deadline at a
        // spend-time tip (journeys r8 R8-23).
        let note = if tr && only.is_some() {
            format!(
                " (seat @{x} of the card; the policy's key numbers differ: this run with `--as policy` prints the map of policy keys)"
            )
        } else if tr {
            format!(
                " (seat @{x} of the card; the policy's key numbers differ: `mr member --as policy` prints the map of policy keys)"
            )
        } else {
            String::new()
        };
        out.push(format!("key @{x} alone spends {when}{note}"));
    }
    Ok(out)
}

/// "`<keys>` path opens `<date>` (N years)" (spec §6 "Far locks"): for every
/// path of member (e, s) with a shifted, to-deadline or add-deadline lock,
/// its opening for a deposit at the tip (dates at 9 minutes a block) and
/// the years from the tip; where a block-based lock sets the opening above
/// the tip, "`<keys>` path is estimated to open between `<e>` and `<l>`
/// (block `<H>`, `<W>`)" (spec §17 row 5).
pub fn path_opens_lines(ev: &Evaluator, e: u64, s: usize, tip: Tip) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    for (p, q) in ev.member_key_sets(e, s)? {
        let moved = p
            .locks
            .iter()
            .any(|l| matches!(l.origin, LockOrigin::Shift(_) | LockOrigin::Deadline(_)));
        if !moved {
            continue;
        }
        // Every lock passed: no opening to date (the tip's own date read as
        // one, on every later day).
        if p.locks.iter().all(|l| tip_reached(l, tip)) {
            out.push(format!(
                "{} path is {}",
                q.path_text(&p),
                open_now_text(&p.locks, tip)
            ));
            continue;
        }
        let axis = axis_of(&p.locks);
        let t = tip_on(axis, tip);
        let at = opening(&p.locks, axis, Rate::Fast, tip).at(t);
        let years = guard::years_text(at - t, axis);
        // The lock that sets the opening at 540 s: the first block-based
        // lock whose own opening equals the path's (spec §17 item 2). A
        // block lock above the tip prints Form P with its block count: H is
        // an `after(H)`'s height, or the tip's height + v for a block
        // `older(v)`, on either axis. A time lock that sets the opening
        // keeps its date, and a height the tip has reached its years.
        let block = p
            .locks
            .iter()
            .find(|l| l.kind.is_block_based() && lock_opening(l, axis, Rate::Fast, tip).at(t) == at)
            .and_then(|l| {
                let h = match l.kind {
                    LockKind::Blocks => i128::from(tip.height) + i128::from(l.value),
                    _ => i128::from(l.value),
                };
                (h > i128::from(tip.height)).then_some(h)
            });
        out.push(match block {
            Some(h) => format!(
                "{} path is {} (block {}, {})",
                q.path_text(&p),
                tip::band_phrase("estimated to open", h, tip),
                tip::fmt_int(h),
                blocks_wait_text(h - i128::from(tip.height))
            ),
            None => format!(
                "{} path opens {} ({years} years)",
                q.path_text(&p),
                guard::axis_date(axis, at, tip)
            ),
        });
    }
    Ok(out)
}

/// The seats a `member --for-spend` run signs with (errata E51 item 15):
/// the seats its given seeds fill or agree with, or, when it was given no
/// seed, the seats its plates and records fill (a run of plates alone signs
/// on the devices that hold their seeds). A kit's plates are the seats whose
/// seeds it does not hold (spec §5c L5596-5597), so beside a seed they sign
/// nothing.
pub fn signers(seeds: &BTreeSet<u8>, plates: &BTreeSet<u8>) -> BTreeSet<u8> {
    if seeds.is_empty() {
        plates.clone()
    } else {
        seeds.clone()
    }
}

/// How far `signers` sign a path ([`path_verdict`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signs {
    /// Every signature it needs.
    All,
    /// Some, not all: a co-signer's path.
    Some,
    /// None.
    No,
}

/// Whether `signers` sign path `p` of slot `s`, and how it is said: "WHO sign
/// it", or what the signers lack (errata E51 item 15; E54 R4-15: the recipe's
/// step (3) labels each path by the same verdict). The first is how far they
/// sign it ([`Signs`]). `p`, `q` and `signers` are in card seats (`map`'s
/// [`CardSeatMap::path_to_card`] and [`CardSeatMap::quorum_to_card`] of the
/// evaluator's `local`); the evaluator is asked in its own seats (J3 Build
/// impact (13)).
#[allow(clippy::too_many_arguments)]
fn path_verdict(
    ev: &Evaluator,
    map: &CardSeatMap,
    s: usize,
    local: &crate::paths::Path,
    p: &crate::paths::Path,
    q: &crate::paths::Quorum,
    signers: &BTreeSet<u8>,
    who: &str,
) -> Result<(Signs, String), Error> {
    use crate::paths::Quorum;
    Ok(match q {
        Quorum::Sets(sets) => {
            if sets.iter().any(|x| x.is_subset(signers)) {
                (Signs::All, format!("{who} sign it"))
            } else {
                let (text, partial) = share_text(sets, signers, who);
                (if partial { Signs::Some } else { Signs::No }, text)
            }
        }
        _ => match ev.min_signers_within(s, local, &map.set_to_local(signers))? {
            Some(_) => (Signs::All, format!("{who} sign it")),
            None if !p.keys.is_disjoint(signers) => (
                Signs::Some,
                format!("{who} give some of the signatures it needs, not all"),
            ),
            None => (Signs::No, "nothing you gave signs it".to_owned()),
        },
    })
}

/// Whether a spend at the tip meets the absolute lock `l`: a height at or
/// below the tip's, a time below the tip's median time past (BIP 113: the
/// next block's cutoff is `tip.time`, and the lock must be below it).
fn tip_reached(l: &crate::paths::PathLock, tip: Tip) -> bool {
    match l.kind {
        LockKind::Height => l.value <= tip.height,
        LockKind::Time => l.value < tip.time,
        LockKind::Blocks | LockKind::Seconds => false,
    }
}

/// How long after a date `open_now_text` still names the median time: a
/// block's own time may be 2 hours ahead of the network's, and the median
/// time past runs about an hour behind it.
const MEDIAN_TIME_NEAR: i64 = 7_200;

/// "open now", the tip past every lock of `absolute`; where the latest date
/// passed less than [`MEDIAN_TIME_NEAR`] seconds ago, with the reason a node
/// may still refuse the spend: `--time` given as a clock's time.
fn open_now_text(absolute: &[crate::paths::PathLock], tip: Tip) -> String {
    let date = absolute
        .iter()
        .filter(|l| l.kind == LockKind::Time)
        .map(|l| l.value)
        .max();
    match date {
        Some(at) if tip.time - at < MEDIAN_TIME_NEAR => {
            "open now, if `--time` is the tip's `mediantime` (it runs about an hour behind the clock, and nodes refuse the spend as non-final until it is past the lock)".to_owned()
        }
        _ => "open now".to_owned(),
    }
}

/// `member --for-spend`'s path list (errata E51 item 15; spec §7 `member`
/// L9973-9978, §7a): for each path of member (e, s), whether `signers`
/// ([`signers`]; `by_seeds` when they are the seeds') sign it, and when it
/// opens for a spend at the tip: its absolute locks by date (dates at 9
/// minutes a block, as [`path_opens_lines`]), its relative ones from each
/// UTXO's confirmation. `signers` and every seat printed are card seats;
/// `map` is the shape's ([`crate::card::CardShape::card_seat_map`]): each
/// path and key set the evaluator gives in the shape's own `@j` is mapped to
/// card seats before it is compared or printed (J3 Build impact (13)).
pub fn spend_path_lines(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    signers: &BTreeSet<u8>,
    by_seeds: bool,
    map: &CardSeatMap,
) -> Result<Vec<String>, Error> {
    let mut out = vec![format!(
        "the paths of member ({e}, {s}), by what you gave (seats in the card's numbering; dates for the tip):"
    )];
    let who = if by_seeds {
        "your seeds"
    } else {
        "the devices of your plates"
    };
    for (local, lq) in ev.member_key_sets(e, s)? {
        let p = map.path_to_card(&local);
        let q = map.quorum_to_card(&lq);
        let (_, sign) = path_verdict(ev, map, s, &local, &p, &q, signers, who)?;
        let absolute: Vec<crate::paths::PathLock> = p
            .locks
            .iter()
            .filter(|l| l.kind.is_absolute())
            .copied()
            .collect();
        let mut when = if absolute.iter().all(|l| tip_reached(l, tip)) {
            open_now_text(&absolute, tip)
        } else {
            let axis = axis_of(&absolute);
            let t = tip_on(axis, tip);
            // Never before the tip: `opening` holds it at the deposit.
            let at = opening(&absolute, axis, Rate::Fast, tip).at(t);
            if axis == crate::paths::Axis::Height {
                // Form P (the date band): the path's opening, a height above
                // the tip.
                format!(
                    "is {} (block {}, {})",
                    tip::band_phrase("estimated to open", at, tip),
                    tip::fmt_int(at),
                    guard::wait_text(at - t, axis)
                )
            } else {
                format!(
                    "opens {} ({})",
                    guard::axis_date(axis, at, tip),
                    guard::wait_text(at - t, axis)
                )
            }
        };
        // A path with no absolute lock opens only after the wait ("opens
        // 409 days after each UTXO confirms"), not "open now, then …"
        // (errata E52 R2-36).
        let mut first = absolute.is_empty();
        for l in p.locks.iter().filter(|l| !l.kind.is_absolute()) {
            // A block `older()` prints its block count and range (spec §17
            // row 3); a time `older()` keeps its days.
            let wait = match l.kind {
                LockKind::Blocks => blocks_wait_text(i128::from(l.value)),
                _ => days_text(i128::from(l.value) * 512),
            };
            if first {
                when = format!("opens {wait} after each UTXO confirms");
                first = false;
            } else {
                when.push_str(&format!(", then {wait} after each UTXO confirms"));
            }
        }
        // The quorum the role table shows ("3 of @0, …"), else the keys
        // (errata E52 R2-23).
        let keys = q
            .text(&p.keys, &|k| format!("@{k}"))
            .unwrap_or_else(|| p.keys_text());
        out.push(format!("  path {keys}: {sign}; {when}"));
    }
    Ok(out)
}

/// What a path needs of `signers`, which sign none of its minimal key sets
/// `sets` alone (review r1-M-1 of errata E51 item 15): the sets that lack
/// the fewest seats are the nearest; their shortfalls are every
/// alternative ("@0 or @2", "any 2 of @0, @1, @3, @4"), never one picked;
/// what the signers give is said when they give a signature: "WHO give
/// 1 of the 2 signatures it needs; the rest: …", else "nothing you gave
/// signs it: it needs …".
fn share_text(sets: &[BTreeSet<u8>], signers: &BTreeSet<u8>, who: &str) -> (String, bool) {
    let lack = |x: &BTreeSet<u8>| x.difference(signers).copied().collect::<BTreeSet<u8>>();
    let Some(d) = sets.iter().map(|x| lack(x).len()).min() else {
        return ("nothing you gave signs it".to_owned(), false);
    };
    let nearest: Vec<&BTreeSet<u8>> = sets.iter().filter(|x| lack(x).len() == d).collect();
    let mut rest: Vec<BTreeSet<u8>> = nearest.iter().map(|x| lack(x)).collect();
    rest.sort();
    rest.dedup();
    let rest = alternatives_text(&rest, d);
    let gives: BTreeSet<(usize, usize)> = nearest.iter().map(|x| (x.len() - d, x.len())).collect();
    match gives.iter().next() {
        Some((0, _)) if gives.len() == 1 => {
            (format!("nothing you gave signs it: it needs {rest}"), false)
        }
        Some((g, t)) if gives.len() == 1 => (
            format!("{who} give {g} of the {t} signatures it needs; the rest: {rest}"),
            true,
        ),
        _ => (
            format!("{who} give some of the signatures it needs; the rest: {rest}"),
            true,
        ),
    }
}

/// The shortfalls `alts` (each `d` seats) as text: one set as its seats;
/// every `d`-subset of their union as "@0 or @2" (d = 1) or "any 2 of @0,
/// @1, @3, @4"; else the sets joined by " or ", seats by " and ".
fn alternatives_text(alts: &[BTreeSet<u8>], d: usize) -> String {
    let list = |v: &BTreeSet<u8>, sep: &str| {
        v.iter()
            .map(|k| format!("@{k}"))
            .collect::<Vec<_>>()
            .join(sep)
    };
    if let [one] = alts {
        return list(one, ", ");
    }
    let union: BTreeSet<u8> = alts.iter().flatten().copied().collect();
    let choose = (0..d).fold(1u128, |c, i| {
        c * (union.len() - i) as u128 / (i as u128 + 1)
    });
    if d >= 1 && alts.len() as u128 == choose {
        return if d == 1 {
            list(&union, " or ")
        } else {
            format!("any {d} of {}", list(&union, ", "))
        };
    }
    alts.iter()
        .map(|v| list(v, " and "))
        .collect::<Vec<_>>()
        .join(" or ")
}

/// Whether a `member --for-spend` run's given seeds `seeds` have the
/// heir's shape (review r1-I-1 of errata E51 item 15), for the line
/// [`HEIR_SWEEP`] after the migrate-on-spend advice (which every run
/// prints, spec §7a L11186-11188). Read at slot 0 of the first receivable
/// epoch for the tip and a lead of `lead` but at least the short-delay
/// threshold (2,017 blocks, one past the 2,016 threshold, or one second
/// past 2,016 × 660 s of time; review rc-N-5), so that it
/// does not depend on `--min-lead` (review r2-N-1; where an heir's paths
/// are not yet open, spec §5c L5614-5641), with every other seat's key
/// **present**: the
/// seeds are in a minimal signing set of no path open today (its locks
/// within the short-delay threshold of a deposit at the tip, at 660 s a
/// block, as §5c's heir test) and of some later path. A co-signer of a
/// k-of-n (k ≥ 2) is in a signing set of the open k-of-n, so never has
/// it; one heir of a 2-of-2 of heirs is in the later path's set, so has
/// it. A run given no seed, or on a card with no receivable epoch at the
/// tip, cannot be told: `false`.
pub fn heir_run(
    ev: &Evaluator,
    tip: Tip,
    lead: Lead,
    seeds: &BTreeSet<u8>,
    map: &CardSeatMap,
) -> Result<bool, Error> {
    Ok(heir_shape(ev, tip, lead, seeds, map)? == Some(true))
}

/// [`heir_run`], with a run that cannot be told (no seed given, or no
/// receivable epoch at the tip) as `None` (errata E53 R3-3: step (3) of
/// the recipe then names both destinations, [`SweepTo::Unknown`]).
/// `seeds` are card seats; each key set the evaluator gives in the shape's
/// own `@j` is mapped by `map` (the shape's
/// [`crate::card::CardShape::card_seat_map`]) before it is compared (J3
/// Build impact (13)).
pub fn heir_shape(
    ev: &Evaluator,
    tip: Tip,
    lead: Lead,
    seeds: &BTreeSet<u8>,
    map: &CardSeatMap,
) -> Result<Option<bool>, Error> {
    use crate::paths::{Axis, Quorum};
    if seeds.is_empty() {
        return Ok(None);
    }
    // Read at a lead past the short-delay threshold (at 660 s a block for
    // the time axis), so the answer does not hang on `--min-lead`: at a
    // shorter lead the first receivable epoch's heir path can open within
    // the threshold and read as "open today" (review r2-N-1 of E51 items
    // 12, 15, 16). Where no epoch is receivable at that lead, the lead
    // given.
    let short = guard::SHORT_DELAY_BLOCKS;
    let floor = Lead {
        blocks: lead
            .blocks
            .max(i64::try_from(short + 1).unwrap_or(i64::MAX)),
        seconds: lead
            .seconds
            .max(i64::try_from(short * Rate::Slow.seconds() + 1).unwrap_or(i64::MAX)),
    };
    let first = |l: Lead| ev.try_first_receivable_epoch(tip, l).ok().flatten();
    let Some(e) = first(floor).or_else(|| first(lead)) else {
        return Ok(None);
    };
    let (mut now, mut later) = (false, false);
    for (p, q) in map.key_sets_to_card(&ev.member_key_sets(e, 0)?) {
        let in_set = match &q {
            Quorum::Sets(sets) => sets.iter().any(|x| !x.is_disjoint(seeds)),
            _ => !p.keys.is_disjoint(seeds),
        };
        if !in_set {
            continue;
        }
        let axis = axis_of(&p.locks);
        let t = tip_on(axis, tip);
        let wait = (opening(&p.locks, axis, Rate::Slow, tip).at(t) - t).max(0);
        let secs = match axis {
            Axis::Height => wait * Rate::Slow.seconds(),
            Axis::Time => wait,
        };
        if within_threshold(Some(secs), Rate::Slow) {
            now = true;
        } else {
            later = true;
        }
    }
    Ok(Some(!now && later))
}

/// [`heir_shape`] for a run that may have been given the hot child's own
/// words (spec §7 `member`, journeys r4 R4-14): `hot_own` is the hot seat
/// when a given seed is the hot child itself (not derived from a given
/// parent, which counts the child). The run is tested with the child
/// counted and with it set aside, as §5c's heir test and its `hot` rerun
/// are; the counted test decides, except that where only the set-aside
/// test finds the heir's shape the run cannot be told
/// ([`HeirShape::SetAside`]). `seeds` and `hot_own` are card seats, `map`
/// the shape's, as [`heir_shape`] reads them.
pub fn heir_shape_hot(
    ev: &Evaluator,
    tip: Tip,
    lead: Lead,
    seeds: &BTreeSet<u8>,
    hot_own: Option<u8>,
    map: &CardSeatMap,
) -> Result<HeirShape, Error> {
    let counted = heir_shape(ev, tip, lead, seeds, map)?;
    if counted != Some(true) {
        if let Some(h) = hot_own.filter(|h| seeds.contains(h)) {
            let mut aside = seeds.clone();
            aside.remove(&h);
            if heir_shape(ev, tip, lead, &aside, map)? == Some(true) {
                return Ok(HeirShape::SetAside);
            }
        }
    }
    Ok(match counted {
        Some(true) => HeirShape::Heir,
        Some(false) => HeirShape::NotHeir,
        None => HeirShape::Unknown,
    })
}

/// [`heir_shape_hot`]'s answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeirShape {
    /// The heir's shape.
    Heir,
    /// The owner's or a co-signer's run.
    NotHeir,
    /// Cannot be told: no seed given, or no receivable epoch.
    Unknown,
    /// Cannot be told: only the test with the hot child set aside finds
    /// the heir's shape; both destinations and [`HEIR_SWEEP_HOT_SET_ASIDE`]
    /// print (R4-14).
    SetAside,
}

/// [`HEIR_SWEEP`] for a run whose heir's shape only the test with the hot
/// child set aside finds (spec §7 `member`, journeys r4 R4-14, reviews
/// r121 I-3, r122 I-2).
pub const HEIR_SWEEP_HOT_SET_ASIDE: &str = "if you are an heir spending after the owner (the seeds given, the hot child set aside, sign no path of slot 0 that is open today, only a later one): sweep every UTXO with no change to a wallet of your own, as step (3) above builds it, not to the current epoch (§7a)";

/// What `member --for-spend` prints after [`MIGRATE_ON_SPEND`] to a run
/// with the heir's shape ([`heir_run`]; review r1-I-1 of errata E51 item
/// 15, journey J3 F4): the advice stays, and the heir is pointed to §7a's
/// no-change sweep (step (3) of "Sweep on stock Core", L10987-10990).
pub const HEIR_SWEEP: &str = "if you are an heir spending after the owner (the seeds given sign no path of slot 0 that is open today, only a later one): sweep every UTXO with no change to a wallet of your own, as step (3) above builds it, not to the current epoch (§7a)";

/// Spec §6: `member` and `address` at slot 0 of a card with marked rows.
pub const SLOT0_WHOLE_TEMPLATE: &str =
    "slot 0 is the whole template: every path of every wallet on this card";

/// Spec §7 `member`: `--compromised` without `--for-spend`.
pub const COMPROMISED_MEMBER: &str = "this card is compromised: its members are sources to sweep, never wallets to register or fund; §7a: to sweep one, rerun with `--for-spend`";

/// Spec §6: what `member --for-spend` prints on stderr (*default* text
/// around the spec's "not for receiving").
pub const NOT_FOR_RECEIVING: &str = "not for receiving: this member is printed to spend from; Core imports it inactive, but other coordinators hand out its addresses, so never derive a destination from it (§7a)";

/// Spec §7a "Migrate on spend" (the text is the spec's).
pub const MIGRATE_ON_SPEND: &str = "migrate on spend: when you spend from an older epoch anyway, send the change and this member's other UTXOs to the current epoch at the same slot (slot 0 when `mr address` refuses that slot as open, §7a) in the same transaction; migrate in a low-fee period after the new epoch opens, not at the deadline; a consolidating sweep links this member's UTXOs on chain and, in `wsh`, reveals the heir key and deadline";

/// Spec §7 `create` "The closing checklist" (spec PR 23, `80ec935`; §7a,
/// §9 Q4): the Coldcard line. Found by the M15 signet rehearsal: a
/// Coldcard signs as the first registered wallet whose key origins match,
/// and keeps one wallet per PSBT. `create` prints it on every set, tap-leaf
/// sets included; `member` prints it on stderr on every run (spec §7
/// `member`, spec PR 24, journeys r3), since a co-signer or heir who
/// registers or signs a member never sees that checklist.
pub const COLDCARD_FIRST_MATCH: &str = "a Coldcard signs as the first registered wallet with the same keys unless you start from the member's own wallet (Settings > Multisig/Miniscript > <wallet> > Sign PSBT, then load the PSBT from microSD, Virtual Disk, NFC or QR) or a host sends that wallet's name over USB; if it refuses ('spk mismatch') or shows another member's name, sign that way; one member per PSBT";

/// Spec §7a "Hot device lost or stolen", **Destination**: what `member
/// --compromised --for-spend` prints in place of the migrate-on-spend
/// advice.
pub fn destination_rule() -> Vec<String> {
    vec![
        // Spec §5f *The hot-device recipe per shape* (fold J, slice J3,
        // Build impact (10), with its erratum J3-PLAN-OPEN Q9, B+): the
        // header, (a), (b) and (c) lines; the others unchanged.
        "destination (§7a): never a member of a compromised card; always a place where a path of \
         your own cold keys is open from the moment the funds arrive and no key of the lost \
         device or of a compromised seed can spend, in this order:"
            .into(),
        "  (a) a member of another card already in every kit on which no compromised seed (a \
         stolen one, or a child that was ever on the lost device, or on any device or cloud \
         backup synced with it) fills any seat, and such a path is open (take it with `mr \
         address` on that card, every receive guardrail on)"
            .into(),
        "  (b) a member of this card's successor (`mr lost-or-stolen`, given every item that is \
         lost or stolen, prints its command), once it is in every kit, in a shape that replaces \
         a swept one or a shape it carries over, where such a path is open (take it with `mr \
         address` on the successor)"
            .into(),
        "  (c) when neither is ready before the thief can act, a plain cold single-sig wallet of \
         yours outside every card, on a fresh seed made from nothing you hold, as a waypoint: \
         move it into (b) as soon as (b) is in every kit"
            .into(),
        "in a race (a UTXO whose hot path is open now) only (a) or (c) is ready in time: prepare \
         (c)'s address before anything else"
            .into(),
        "never a member whose remaining paths are only an heir's or a co-signer quorum you cannot \
         assemble now: funds sent there are never yours again"
            .into(),
    ]
}

/// The child entry's text as the bundle checklist prints it,
/// `<L>/<len>/<i>:86:0`.
pub fn cheap_hot_wallet_entry(hot: &HotEntry) -> String {
    format!("{}:86:0", child_text_of(hot))
}

/// `<L>/<len>/<i>`, as `export --child` takes it.
fn child_text_of(hot: &HotEntry) -> String {
    format!(
        "{}/{}/{}",
        letter_char(hot.parent),
        hot.length.words(),
        hot.index
    )
}

/// The `mr export` command that lists what a cheap hot wallet holds (spec
/// §5c, §7a step (2); errata E54 R4-18; journeys r5 R5-6(b) and its review
/// r163 M-6): the lost child's own words, declared with `--child`, scan it
/// whatever the parent's passphrase, which `export` cannot take; the run's
/// network and tip are filled in, the card and the child's words left as
/// MR1_CARD and HOT_CHILD_WORDS ([`cheap_hot_wallet_glosses`]).
pub fn cheap_hot_wallet_scan_command(
    hot: &HotEntry,
    network: Network,
    tip: Tip,
    card: &crate::card::Card,
) -> String {
    // The run's seeds nothing on the card confirms, `export` refuses
    // without the flag (spec §18 item 6).
    let flag = if hot_seat_unconfirmed(card, hot) {
        " --accept-unconfirmed-seeds"
    } else {
        ""
    };
    format!(
        "mr export {} --network {network} --seeds - --child 1={} --height {} --time {} --next 0:{}{flag}",
        guard::CARD_PLACEHOLDER,
        child_text_of(hot),
        tip.height,
        tip.time,
        cheap_hot_wallet_entry(hot)
    )
}

/// Whether the card neither keys nor declares a fingerprint other than
/// `00000000` for a seat the entry's child fills: nothing on it checks that
/// child (spec §18 item 6).
pub fn hot_seat_unconfirmed(card: &crate::card::Card, hot: &HotEntry) -> bool {
    let seats = card.card_seats();
    card.seat_letters
        .iter()
        .enumerate()
        .filter(|(_, l)| **l == hot.child_letter)
        .any(|(i, _)| {
            let keyed = seats.xpubs.get(i).is_some_and(Option::is_some);
            let declared = seats
                .fingerprints
                .get(i)
                .copied()
                .flatten()
                .is_some_and(|f| f.to_string() != "00000000");
            !keyed && !declared
        })
}

/// What the scan command's MR1_CARD and HOT_CHILD_WORDS stand for (spec §5c,
/// journeys r5 R5-6(b)), after ", ".
pub fn cheap_hot_wallet_glosses(set_id: &str, hot: &HotEntry) -> String {
    format!(
        "{} being the strings of compromised set {set_id}'s card and HOT_CHILD_WORDS the lost child's own words, re-derived from seed {} with its passphrase, if it has one, by BIP 85 at m/83696968'/39'/0'/{}'/{}' on a clean signer, never taken from the lost device's backup (§7a)",
        guard::CARD_PLACEHOLDER,
        letter_char(hot.parent),
        hot.length.words(),
        hot.index
    )
}

/// The cheap hot wallet of a lost device, after the destination rule (spec
/// §7 `member`, §7a step (2); errata E54 R4-18; journeys r5 review r164
/// M-3): the thief can drain it at once, so what it holds is swept first,
/// to a place (a) or (c) of the rule names. The scan command and its
/// glosses are `create`'s, with this run's tip.
pub fn cheap_hot_wallet_line(
    hot: &HotEntry,
    set_id: &str,
    network: Network,
    tip: Tip,
    card: &crate::card::Card,
) -> String {
    format!(
        "the cheap hot wallet {}: the thief can drain it at once (see what it holds with `{}` (at its seeds prompt, HOT_CHILD_WORDS), {}); sweep what it holds first, if you can race the thief, to (a) or (c) above, and count it as lost (§7a step (2))",
        cheap_hot_wallet_entry(hot),
        cheap_hot_wallet_scan_command(hot, network, tip, card),
        cheap_hot_wallet_glosses(set_id, hot)
    )
}

/// Every child entry of a bundle list, in its order, each once (spec §7
/// `member`, journeys r5 review r165 N-2: `member` cannot know which child
/// was lost, so the cheap hot wallet line covers any child entry).
pub fn child_entries(bundle: &[crate::header::BundleEntry]) -> Vec<HotEntry> {
    let mut out: Vec<HotEntry> = Vec::new();
    for e in bundle {
        if let crate::header::BundleEntry::Account {
            seed:
                crate::header::AccountSeed::Letter {
                    letter,
                    child: Some(c),
                },
            ..
        } = e
        {
            let h = HotEntry {
                parent: *letter,
                length: c.length,
                index: u32::from(c.index),
                child_letter: c.child_letter,
            };
            if !out.contains(&h) {
                out.push(h);
            }
        }
    }
    out
}

/// Spec §7 `member`: the one-line reminder on a card whose hot seat is
/// filled, "hot child \<len\>/\<i\> of seed \<L\>: if its device was ever lost,
/// rerun with `--compromised` (§7a)".
pub fn compromised_reminder(hot: &HotEntry) -> String {
    let len = match hot.length {
        ChildLength::Words12 => 12,
        ChildLength::Words24 => 24,
    };
    format!(
        "hot child {len}/{} of seed {}: if its device was ever lost, rerun with `--compromised` \
         (§7a)",
        hot.index,
        letter_char(hot.parent)
    )
}

/// One path's lock fields for §7a's spend recipe step (3), filled in.
///
/// `note` is the path's signer verdict when the run gave signers (errata
/// E54 R4-15): "your seeds sign it", or what they lack and to skip it. It
/// ends the line: the line's head, `  the @i path: `, is what the regtest
/// rows (and a reader) look a path up by.
fn recipe_path_line(p: &crate::paths::Path, keys: &str, note: Option<&str>) -> String {
    let note = note.map_or(String::new(), |n| format!(" ({n})"));
    let absolute: Vec<_> = p.locks.iter().filter(|l| l.kind.is_absolute()).collect();
    let relative: Vec<_> = p.locks.iter().filter(|l| !l.kind.is_absolute()).collect();
    if absolute.is_empty() && relative.is_empty() {
        return format!("  the {keys} path: no lock: the defaults work{note}");
    }
    let mut parts = Vec::new();
    if let Some(l) = absolute.iter().max_by_key(|l| l.value) {
        let final_at = match l.kind {
            LockKind::Height => "the tip's height is at least it",
            _ => "the tip's median time past is above it (BIP 113)",
        };
        parts.push(format!(
            "`locktime` {} (final at the next block once {final_at}), every input's `sequence` \
             below 0xffffffff",
            l.value
        ));
    }
    for l in &relative {
        let (seq, when) = match l.kind {
            LockKind::Blocks => (
                l.value,
                format!(
                    "send once the UTXO has at least {} confirmation{}, counting the block that \
                     confirmed it",
                    l.value,
                    if l.value == 1 { "" } else { "s" }
                ),
            ),
            _ => (
                l.value | (1 << 22),
                format!(
                    "send once median time past has advanced {} seconds since the UTXO \
                     confirmed, measured as BIP 68 does",
                    l.value * 512
                ),
            ),
        };
        parts.push(format!(
            "that input's `sequence` {seq} (the older() as written), transaction version 2; {when}"
        ));
    }
    format!("  the {keys} path: {}{note}", parts.join("; "))
}

/// Who signs the run's spend, for step (3)'s labels (errata E54 R4-15): the
/// seats [`signers`] gives, and whether they are the seeds' (else the
/// plates').
pub struct Signing<'a> {
    /// The seats the run signs with (empty when none is known: no labels).
    pub signers: &'a BTreeSet<u8>,
    /// Whether the signers are the given seeds' seats.
    pub by_seeds: bool,
}

/// The `mr member` command the recipe prints for its steps (errata E52
/// R2-S5): `head` is the command up to its output form, `tail` what follows
/// it (the tip and the key flags, with capital placeholders for the keys
/// and seeds), so a step can write `{head} --as policy {tail}`.
pub struct RecipeCall {
    /// The network, for `bitcoin-cli`'s chain option.
    pub network: Network,
    /// `mr member <card> --network N --epoch E --slot S --for-spend`.
    pub head: String,
    /// `--height H --time T [--keys MK1_PLATES] [--seeds -]`.
    pub tail: String,
    /// What follows each printed command's closing backquote when its tail
    /// has `--seeds -`: ` (at its seeds prompt, GIVEN_SEED_1,…)`, else empty
    /// (errata E92).
    pub seeds_at: String,
    /// The first and last index the JSON's range covers.
    pub range: [u64; 2],
}

/// Where step (3) of [`spend_recipe`] tells the run to sweep to (errata
/// E53 R3-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepTo {
    /// The owner's or a co-signer's run: the current epoch's address.
    Current,
    /// A run with the heir's shape ([`heir_run`]).
    Heir,
    /// A run given no seed: who runs it cannot be told.
    Unknown,
    /// A `--compromised` run: §7a's destination rule.
    Compromised,
}

impl SweepTo {
    /// What DESTINATION is in step (3) (errata E53 R3-3; journeys r3 J3
    /// N2): the heir's run never sends to `mr address`'s address, the
    /// current epoch's member, whose paths open to the owner's keys before
    /// the heir's (it folds [`HEIR_SWEEP`] into the step); a run that
    /// cannot be told says both; a compromised card's run follows §7a's
    /// destination rule ([`destination_rule`]), printed after the recipe.
    pub fn destination(self) -> &'static str {
        match self {
            SweepTo::Current => "the address `mr address` gave",
            SweepTo::Heir => {
                "an address of a wallet of your own, never this card's: as an heir spending after the owner, sweep with no change out of the card, not to the current epoch, whose paths open to the other keys before yours (§7a)"
            }
            SweepTo::Unknown => {
                "the address `mr address` gave, or, if you are an heir spending after the owner, an address of a wallet of your own, never this card's (§7a)"
            }
            SweepTo::Compromised => {
                "a place the destination rule below names, never an address of this card"
            }
        }
    }
}

/// Spec §7a, mainnet only: what DESTINATION may be, directly under step (3).
///
/// BIP 141 gives a witness version of 2 or higher no rules, so before an
/// upgrade gives it some, whoever mines a block can spend such an output;
/// Core takes the address in `sendall` all the same (Core 31.1). On the
/// other networks the coins have no value and addresses start differently.
pub const DESTINATION_KINDS: &str = "  check DESTINATION before you fill it in: use an address that starts with bc1q or bc1p (capitals are fine), 1 or 3. Do not use any other kind, such as bc1z, unless you know that the Bitcoin upgrade for it is active. Until it is, anyone who mines a block can take the coins, and Core may accept the address without a warning.";

/// Why each path has a second command (spec §7a *Sweep on stock Core*).
const PSBT_VERSION_0: &str = " Each path has two commands that make the same sweep: run one. Core 32 and later return a PSBT of version 2 from the first, and some signers and programs refuse that, Core 31 and earlier among them; the second, with `psbt_version=0`, returns a version 0 PSBT. Core 31 and earlier do not know `psbt_version`: there run the first, which returns version 0.";
/// TOTAL in the second command, where step (3) does not explain it yet.
const TOTAL_OF_SECOND: &str = " In the second, TOTAL is the sum of the `amount`s step (2) lists for those UTXOs, in BTC: Core refuses a TOTAL that is too high, and with one that is too low the rest goes to DESTINATION as a second output.";

/// A path's `locktime` and its inputs' `sequence`, as Core takes them: the
/// guard excludes mixed height/time and blocks/seconds on a path, so of
/// several locks of one kind the largest counts.
fn recipe_locks(p: &crate::paths::Path) -> (Option<i64>, Option<i64>) {
    let locktime = p
        .locks
        .iter()
        .filter(|l| l.kind.is_absolute())
        .map(|l| l.value)
        .max();
    let sequence = p
        .locks
        .iter()
        .filter(|l| !l.kind.is_absolute())
        .map(|l| match l.kind {
            LockKind::Blocks => l.value,
            _ => l.value | (1 << 22),
        })
        .max();
    (locktime, sequence)
}

/// The `sendall` command of one path (errata E52 R2-S5, review r1 I-1, M-1):
/// `locktime` and the inputs' `sequence` carry the path's lock fields, as the
/// line above it says; `psbt` because the wallet only watches; `fee_rate` as
/// the capital `FEE_RATE` (sat/vB), since a node with no fee estimates
/// refuses `sendall` without one (spec §9 Q42, owner). Every path
/// names `inputs`, the swept member's UTXOs: step (1) imports every member
/// into one wallet, and `sendall` without `inputs` spends every UTXO the
/// wallet holds. A relative lock puts the input's `sequence` in each object;
/// an absolute lock needs `locktime` and a `sequence` below 0xffffffff,
/// which the wallet's default (replaceable) gives; a path with no lock needs
/// neither. The line is the command alone (prose after it would reach the
/// shell); step (3) says one object per UTXO.
fn recipe_sendall(cli: &str, p: &crate::paths::Path) -> String {
    let (locktime, sequence) = recipe_locks(p);
    let mut options = Vec::new();
    options.push(match sequence {
        Some(seq) => format!("\"inputs\":[{{\"txid\":\"TXID\",\"vout\":VOUT,\"sequence\":{seq}}}]"),
        None => "\"inputs\":[{\"txid\":\"TXID\",\"vout\":VOUT}]".to_owned(),
    });
    if let Some(l) = locktime {
        options.push(format!("\"locktime\":{l}"));
    }
    options.push("\"psbt\":true".to_owned());
    // The fee rate, a capital the reader fills in (sat/vB): a node with no
    // fee estimates refuses `sendall` without one (spec §9 Q42, owner,
    // 2026-10-04).
    options.push("\"fee_rate\":FEE_RATE".to_owned());
    format!(
        "    {cli} -rpcwallet=WALLET_NAME -named sendall recipients='[\"DESTINATION\"]' options='{{{}}}'",
        options.join(",")
    )
}

/// The `walletcreatefundedpsbt` command of a `tr()` script path (errata E167;
/// owner, 2026-12-28): Core takes every taproot input for a key path's, which
/// is smaller, and `sendall` takes no weight, so it would pay less than the
/// typed FEE_RATE. `weight_wu` is the input's weight by this path
/// ([`crate::cost::tree_max_weights`]). `changeAddress` is DESTINATION too:
/// when TOTAL is typed too low, the rest goes there.
fn recipe_funded(
    cli: &str,
    p: &crate::paths::Path,
    weight_wu: Option<u64>,
    version_0: bool,
) -> String {
    let (locktime, sequence) = recipe_locks(p);
    let sequence = sequence.map_or_else(String::new, |s| format!(",\"sequence\":{s}"));
    let locktime = locktime.map_or_else(String::new, |l| format!(" locktime={l}"));
    let weight = weight_wu.map_or_else(String::new, |w| format!(",\"weight\":{w}"));
    let version = if version_0 { " psbt_version=0" } else { "" };
    format!(
        "    {cli} -rpcwallet=WALLET_NAME -named walletcreatefundedpsbt inputs='[{{\"txid\":\"TXID\",\"vout\":VOUT{sequence}{weight}}}]' outputs='{{\"DESTINATION\":TOTAL}}'{locktime} options='{{\"add_inputs\":false,\"subtractFeeFromOutputs\":[0],\"changeAddress\":\"DESTINATION\",\"fee_rate\":FEE_RATE}}'{version}"
    )
}

/// The input weight of card path `p`, when it is a `tr()` script path: the
/// largest of the script paths with its keys and locks (two leaves can hold
/// the same ones); of all script paths, should none match.
fn script_weight(
    weights: &[crate::cost::PathCost],
    p: &crate::paths::Path,
    map: &CardSeatMap,
) -> Option<u64> {
    if p.key_path {
        return None;
    }
    let scripts = || weights.iter().filter(|w| !w.path.key_path);
    scripts()
        .filter(|w| {
            let q = map.path_to_card(&w.path);
            q.keys == p.keys && q.same_opening(p)
        })
        .map(|w| w.weight_wu)
        .max()
        .or_else(|| scripts().map(|w| w.weight_wu).max())
}

/// §7a "Sweep on stock Core" as `member --for-spend` prints it, with each
/// path's `locktime` and `sequence` filled in and, in step (4), each seat's
/// seat check (`(seat, check)` pairs, stored numbering). Each step is a
/// command that pastes into bash, zsh, dash and fish (no here-document, no
/// command substitution; errata E52 R2-S5): `bitcoin-cli` carries `network`'s
/// chain option ([`crate::export::bitcoin_cli`]), the capitals are for the
/// reader to fill in.
///
/// `policy` is `--as policy`: stdout is then a policy, not the JSON, so step
/// (1) says how to get the JSON (errata E52 R2-22). Step (4) names the run
/// that works for an heir past the deadline, `member … --for-spend --as
/// policy`, in either form (spec §7a L10941-10944).
///
/// `signing`'s seats and every seat step (3) prints are card seats; `map`
/// is the shape's ([`crate::card::CardShape::card_seat_map`]): each path the
/// evaluator gives in the shape's own `@j` is mapped to card seats before it
/// is labelled or printed (J3 Build impact (13)).
#[allow(clippy::too_many_arguments)]
pub fn spend_recipe(
    ev: &Evaluator,
    e: u64,
    s: usize,
    seat_checks: &[(u8, String)],
    policy: bool,
    call: &RecipeCall,
    to: SweepTo,
    signing: &Signing,
    map: &CardSeatMap,
) -> Result<Vec<String>, Error> {
    let tr = matches!(ev.walk().root.body, crate::tree::EBody::Tr { .. });
    // Every path of a `tr()` member with its input's weight (errata E167);
    // empty for any other member.
    let weights = if tr {
        crate::cost::tree_max_weights(ev.member(e, s)?.tree()?)?
    } else {
        Vec::new()
    };
    let scripts = weights.iter().any(|w| !w.path.key_path);
    let key_path = weights.iter().any(|w| w.path.key_path);
    let cli = crate::export::bitcoin_cli(call.network);
    let mut out = vec!["sweep on stock Core (§7a):".to_owned()];
    if call.network == Network::Testnet {
        out.push(crate::export::TESTNET4_NOTE.to_owned());
    }
    out.extend(crate::export::conf_note_lines(call.network));
    out.extend([
        format!(
            "(1) make a watch-only descriptor wallet (Core v{} or later), named for WALLET_NAME in every call below, and import the JSON with `importdescriptors`: its \"timestamp\": 0 rescans from genesis and needs an unpruned node, so import every member to be swept in one call: each run of the command below prints one member's two descriptors as a JSON array, so for several members join their entries into one array, one `[` and one `]` around all of them, before the call",
            if tr { 26 } else { 25 },
        ),
        format!(
            "  `{cli} -named createwallet wallet_name=WALLET_NAME disable_private_keys=true blank=true descriptors=true`"
        ),
        format!(
            "  save the JSON{}: `{} --as descriptor {} > import.json`{}",
            if policy {
                " (this run printed a policy: the JSON is the descriptor form's)"
            } else {
                " (stdout of this run)"
            },
            call.head,
            call.tail,
            call.seeds_at
        ),
        format!(
            "  the JSON covers indexes {} to {} of the member's receive and change chains; for a coin at a higher index I, run it with `--next K`, K being I divided by 1,000 and rounded down (`mr export --next K` finds such a coin)",
            call.range[0], call.range[1]
        ),
        format!(
            "  `tr -d '\\n' < import.json | {cli} {} -rpcwallet=WALLET_NAME -stdin importdescriptors` (`-stdin` takes one argument per line, so `tr` joins the JSON to one line; read each entry's `success`)",
            crate::export::NO_CLIENT_TIMEOUT
        ),
        format!(
            "(2) list the UTXOs, receive and change chains both, and note the `txid` and `vout` of the member to be swept (the wallet holds every member imported in (1)): `{cli} -rpcwallet=WALLET_NAME listunspent`"
        ),
        if scripts {
            format!(
                "(3) sweep with no change: two commands per path below, under that path's lock fields (DESTINATION is {}; the wallet only watches, so each command returns a PSBT to sign; FEE_RATE is the fee rate in sat/vB). Write in `inputs` one object per UTXO of the member (step (2)'s `txid` and `vout`, the rest as printed).{} A path through a script has `walletcreatefundedpsbt` in both, with each input's `weight`: Core takes every taproot input for a smaller one, a key path's, so with `sendall` you would pay a lower fee rate than you type. In every `walletcreatefundedpsbt`, TOTAL is the sum of the `amount`s step (2) lists for those UTXOs, in BTC: Core refuses a TOTAL that is too high, and with one that is too low the rest goes to DESTINATION as a second output. To raise the fee of a sweep through a script before it confirms, run the same `walletcreatefundedpsbt` command with a higher FEE_RATE and sign again; do not use `psbtbumpfee` for it, which takes those inputs for smaller ones too.{}{PSBT_VERSION_0} The commands:",
                to.destination(),
                if key_path {
                    " The key path has `sendall` first: without `inputs`, it sweeps every UTXO of the wallet, other members' too."
                } else {
                    ""
                },
                if key_path {
                    format!(
                        " To raise the fee of a sweep by the key path, `sendall` cannot be run again, since it refuses coins already spent: run `{cli} -rpcwallet=WALLET_NAME -named walletcreatefundedpsbt inputs='[{{\"txid\":\"TXID\",\"vout\":VOUT}}]' outputs='{{\"DESTINATION\":TOTAL}}' options='{{\"add_inputs\":false,\"subtractFeeFromOutputs\":[0],\"changeAddress\":\"DESTINATION\",\"fee_rate\":FEE_RATE}}'` with the same UTXOs, their TOTAL and a higher FEE_RATE, and sign the PSBT it returns. Step (2) no longer lists those UTXOs once the sweep is sent: `{cli} gettxout TXID VOUT false` prints each one's amount as `value`."
                    )
                } else {
                    String::new()
                },
            )
        } else {
        format!(
            "(3) sweep with `sendall`, the simpler no-change sweep: two commands per path below, \
             under that path's lock fields (DESTINATION is {}; the wallet only watches, so `psbt` \
             makes it return a PSBT to sign; FEE_RATE is the fee rate in sat/vB, which `sendall` \
             needs on a node with no fee estimates). In both commands, write in `inputs` one object \
             per UTXO of the member (step (2)'s `txid` and `vout`, the `sequence` as printed): \
             without `inputs`, `sendall` sweeps every UTXO of the wallet, other members' too.{PSBT_VERSION_0}{TOTAL_OF_SECOND} Or \
             build the spend by hand with `walletcreatefundedpsbt`, every UTXO of the member an \
             input (\"add_inputs\": false) and one output with \"subtractFeeFromOutputs\": [0], so \
             there is no change, with a \"fee_rate\" in sat/vB (a node with no fee estimates \
             refuses the call without one), passing the chosen path's lock fields explicitly \
             (Core defaults `locktime` to 0, which fails every after() path):",
            to.destination()
        )
        },
    ]);
    if call.network == Network::Main {
        out.push(DESTINATION_KINDS.to_owned());
    }
    // Each path by what the run gave, the paths it signs first (errata E54
    // R4-15; journey J3 M2): a path the run cannot sign is marked, so the
    // first `sendall` is never one whose PSBT the run cannot finalize.
    let who = if signing.by_seeds {
        "your seeds"
    } else {
        "the devices of your plates"
    };
    let mut listed: Vec<(bool, crate::paths::Path, String, Option<String>)> = Vec::new();
    for (local, lq) in ev.member_key_sets(e, s)? {
        let p = map.path_to_card(&local);
        let q = map.quorum_to_card(&lq);
        let keys = q.path_text(&p);
        if signing.signers.is_empty() {
            listed.push((true, p, keys, None));
            continue;
        }
        let (signs, text) = path_verdict(ev, map, s, &local, &p, &q, signing.signers, who)?;
        // A co-signer's path is the one he builds the PSBT on: the others
        // sign it in step (4), and he does not skip it (errata E56 R6-12;
        // journey J4 M2).
        let note = match signs {
            Signs::All => text,
            Signs::Some => format!(
                "{text}; build its PSBT here and have the other signers sign it in step (4)"
            ),
            Signs::No => format!("{text}; skip it, or add the keys it needs"),
        };
        listed.push((signs == Signs::All, p, keys, Some(note)));
    }
    // The labels tell the paths apart: when the run signs every path they
    // say nothing, and are left out.
    if listed.iter().all(|(signs, ..)| *signs) {
        for l in &mut listed {
            l.3 = None;
        }
    }
    listed.sort_by_key(|(signs, ..)| !*signs);
    for (_, p, keys, note) in &listed {
        out.push(recipe_path_line(p, keys, note.as_deref()));
        match script_weight(&weights, p, map) {
            Some(w) => {
                out.push(recipe_funded(&cli, p, Some(w), false));
                out.push(recipe_funded(&cli, p, Some(w), true));
            }
            None => {
                out.push(recipe_sendall(&cli, p));
                out.push(recipe_funded(&cli, p, None, true));
            }
        }
    }
    // A seed held only as an ms1 plate reaches a signer through its words
    // (errata E54 R4-16; journey J3 M7).
    let restore = if call.tail.contains("--seeds") {
        "; for a seed held as an ms1 plate, restore it from its words on a new or empty signer, and on no other unless its own seed is backed up: on the offline computer, in a shell started with history off, `ms decode -`, type the plate's string and end with Ctrl-D, never the string on the command line; never a root plate (labelled 'may hold funds at nonstandard derivation paths; keep it; never load it on a signer or online device', or 'root <n>, letter A'): on the offline computer, `mr child`, the plate typed at its prompt, prints the words of the seeds it made, register the policy that `--as policy` prints, and sign"
    } else {
        ""
    };
    out.push(format!(
        "(4) sign on the signers that registered the member's policy: run `{} --as policy {}`{}, and check each key the device shows against the xpub text that run printed for it; between participants, and against a seat's mk1 plate, compare each \
         seat's seat check, never the xpub text, which differs by design for a seat filled only \
         from the card; a seat check that differs is a different key: stop{restore}",
        call.head, call.tail, call.seeds_at
    ));
    for (seat, sc) in seat_checks {
        out.push(format!("  seat @{seat}: {sc}"));
    }
    out.push("(5) `finalizepsbt`, then `sendrawtransaction`".to_owned());
    Ok(out)
}

// ---- `address` (spec §7 `address`, §7a) --------------------------------------

/// Spec §5c, §7 `address`: printed on every run.
pub const CHECK_ON_SIGNER: &str =
    "before the first deposit to this shape, check this address on a signer's screen";

/// Spec §7 `address`: `--compromised` at a row that keeps the hot path.
pub const COMPROMISED_ADDRESS: &str = "this card is compromised: no address of it is a deposit or sweep destination, since its hot key is the thief's at every epoch and row that keeps the hot path: where that path is unlocked (slot 0 and every row that keeps it so) it spends at once, and where a row locks it, it spends when the lock elapses; this card is never migrated; take the destination from a new set or another card (§7a)";

/// Spec §7 `address`: `--compromised` at a row that switches the hot path
/// `off`.
pub const RETIRED_ADDRESS: &str = "this card is retired: its xpubs are the thief's, and §7a's recipe moves every fund off it; take the destination from a new set or another card (§7a)";

/// Spec §7 `address` (batch 1, item (5); ruled, owner, 2026-10-11):
/// `--compromised` at shape `k`, which the hot seat is not in and so has no
/// hot path; neither the compromised nor the retired text.
pub fn no_hot_path_address(k: usize) -> String {
    format!(
        "shape {k} has no hot path: this card's hot key spends no member of it, but this card is compromised (a lost hot child on one of its cold seats, §7a, would be the thief's key there); take the destination from a new set or another card (§7a)"
    )
}

/// Spec §7 `address`: the warning for an index of 1000 or more (`index` is
/// an index: no thousands separators).
pub fn index_warning(index: u32) -> String {
    format!(
        "the heir's quick scan reaches index {index} only while an unspent output sits in the top \
         100 of every window of 1000 before it, and `--history` only while no window of 20 \
         before it is unused, or, on a Core rescan, while no 1000 indexes before it are unused \
         and the rescan is repeated until the ranges stop growing (one pass finds it only when \
         some index within 1000 below it confirmed earlier): hand out indexes in order and \
         expect payments in order"
    )
}

/// A seat by its letter (the seat map), for the texts that name seats by
/// letter.
fn seat_letter(letters: &[u8], seat: u8) -> String {
    letters
        .get(usize::from(seat))
        .map_or_else(|| format!("@{seat}"), |l| letter_char(*l).to_string())
}

/// A lock in the "this row leaves these paths" line: an absolute lock by
/// its date, a relative one by its wait after each deposit.
fn lock_words(l: &crate::paths::PathLock, tip: Tip) -> String {
    match l.kind {
        LockKind::Height if l.value > tip.height => format!(
            "after block {} ({})",
            tip::fmt_int(i128::from(l.value)),
            tip::band_text(i128::from(l.value), tip)
        ),
        LockKind::Height => format!("after {}", tip::height_date(l.value, tip)),
        LockKind::Time => format!("after {}", tip::format_date(l.value)),
        LockKind::Blocks => format!(
            "{} after each deposit confirms",
            blocks_wait_text(i128::from(l.value))
        ),
        LockKind::Seconds => format!(
            "{} after each deposit confirms",
            days_text(i128::from(l.value) * 512)
        ),
    }
}

/// One alternative of the counting tree in words (spec §7 `address`, the
/// row-paths line's "Its words"; batch 1 build review r2 K-2, set braces):
/// keys by letter; a `multi` or a `thresh` as "k of {A, B, C}"
/// ([`list_words`]); an `and` as its parts other than locks joined by
/// " and ", then its locks ([`and_words`]); an `or` as its parts joined by
/// " or "; each part of an `and`, an `or` or a list through
/// [`count_part`]; locks after them in this line's own words.
fn count_words(c: &crate::paths::Count, letters: &[u8], tip: Tip) -> String {
    use crate::paths::Count;
    let parts = |v: &[&Count], within: Within| -> Vec<String> {
        v.iter()
            .map(|x| count_part(x, letters, tip, within))
            .filter(|t| !t.is_empty())
            .collect()
    };
    match c {
        Count::Key(k) => seat_letter(letters, *k),
        Count::Multi { k, keys } => {
            let keys: Vec<String> = keys.iter().map(|x| seat_letter(letters, *x)).collect();
            list_words(*k, &keys)
        }
        Count::Const(true) => String::new(),
        Count::Const(false) => "nobody".into(),
        Count::Hash => "a hash preimage".into(),
        Count::Lock { lock, .. } => lock_words(lock, tip),
        Count::And(subs) => {
            let (locks, rest): (Vec<&Count>, Vec<&Count>) =
                subs.iter().partition(|x| matches!(x, Count::Lock { .. }));
            and_words(&parts(&rest, Within::And), &parts(&locks, Within::And))
        }
        Count::Or(subs) => parts(&subs.iter().collect::<Vec<_>>(), Within::Or).join(" or "),
        Count::Thresh { k, subs } => {
            list_words(*k, &parts(&subs.iter().collect::<Vec<_>>(), Within::List))
        }
    }
}

/// Spec §7 `address`, at a row that switches the hot path `off`: "this row
/// leaves these paths: \<path 1: A alone; path 2: 2 of {B, C, H} after
/// \<date\>\>; funds here pass to whoever can satisfy one of them", each path
/// with its threshold, the letters of its seats and its lock, from the
/// member's paths and the seat map (the card records no roles).
pub fn row_paths_line(
    ev: &Evaluator,
    e: u64,
    s: usize,
    letters: &[u8],
    tip: Tip,
) -> Result<String, Error> {
    use crate::paths::Count;
    let count = ev.member_count(e, s, Rate::Slow, tip)?;
    let mut alts = Vec::new();
    let mut flat = vec![count];
    while let Some(c) = flat.pop() {
        match c {
            Count::Or(subs) => flat.extend(subs.into_iter().rev()),
            other => alts.push(other),
        }
    }
    let parts: Vec<String> = alts
        .into_iter()
        .enumerate()
        .map(|(i, c)| format!("path {}: {}", i + 1, row_path_words(c, letters, tip)))
        .collect();
    Ok(format!(
        "this row leaves these paths: {}; funds here pass to whoever can satisfy one of them",
        parts.join("; ")
    ))
}

/// The words of one path of [`row_paths_line`] (spec §7 `address` *Its
/// words*; mr-batch-2 item (10), must-decide B2-MD3): the path simplified
/// first (`literal_simplify`), then a path that is one key reads
/// "\<L\> alone", one that needs nothing "anyone", and any other its
/// `count_words` (a `0` "nobody").
pub fn row_path_words(c: crate::paths::Count, letters: &[u8], tip: Tip) -> String {
    use crate::paths::Count;
    match literal_simplify(c) {
        Count::Key(k) => format!("{} alone", seat_letter(letters, k)),
        Count::Const(true) => "anyone".to_owned(),
        other => count_words(&other, letters, tip),
    }
}

/// [`summary_simplify`] without its first arm (a lock that `open` set is
/// kept: the row-paths line states locks in its own words), recursing into
/// itself (mr-batch-2 item (10)): a `1` folds as the summary folds it.
fn literal_simplify(c: crate::paths::Count) -> crate::paths::Count {
    use crate::paths::Count;
    match c {
        Count::And(subs) => {
            let mut rest: Vec<Count> = subs
                .into_iter()
                .map(literal_simplify)
                .filter(|x| !matches!(x, Count::Const(true)))
                .collect();
            match rest.len() {
                0 => Count::Const(true),
                1 => rest.remove(0),
                _ => Count::And(rest),
            }
        }
        Count::Or(subs) => {
            let subs: Vec<Count> = subs.into_iter().map(literal_simplify).collect();
            if subs.iter().any(|x| matches!(x, Count::Const(true))) {
                Count::Const(true)
            } else {
                Count::Or(subs)
            }
        }
        Count::Thresh { k, subs } => {
            let subs: Vec<Count> = subs.into_iter().map(literal_simplify).collect();
            let m = subs
                .iter()
                .filter(|x| matches!(x, Count::Const(true)))
                .count();
            if m >= k {
                return Count::Const(true);
            }
            let mut rest: Vec<Count> = subs
                .into_iter()
                .filter(|x| !matches!(x, Count::Const(true)))
                .collect();
            if rest.len() == 1 {
                rest.remove(0)
            } else {
                Count::Thresh {
                    k: k - m,
                    subs: rest,
                }
            }
        }
        other => other,
    }
}

/// Spec §7 `address` (batch 1): the shape summary line, printed on a card
/// with two or more shapes just before the address line:
/// `"shape <k> (id <x>) spending paths at (<e>, <s>): <path>; <path>; …"`.
/// `label` is the shape's label (`CardShape::label`); `letters[j]` is the
/// letter of the shape's own seat `@j` (its card seat's letter), since the
/// counting tree names a shape's keys by its own `@j`. It describes member
/// (e, s) alone and compares no shapes.
pub fn shape_summary_line(
    label: &str,
    ev: &Evaluator,
    e: u64,
    s: usize,
    letters: &[u8],
    tip: Tip,
) -> Result<String, Error> {
    let count = ev.member_count(e, s, Rate::Slow, tip)?;
    Ok(format!(
        "{label} spending paths at ({e}, {s}): {}",
        shape_summary_paths(count, letters)
    ))
}

/// The paths of [`shape_summary_line`]: the counting tree's alternatives
/// (its top-level `or` forms and tap tree flattened, in script order, as
/// [`row_paths_line`] takes them), each then simplified
/// (`summary_simplify`, batch 1 build review r1 I-1), a path that is a
/// `Const(false)` (an unspendable internal key) left out, joined by "; ";
/// "nobody" when none is left.
pub fn shape_summary_paths(count: crate::paths::Count, letters: &[u8]) -> String {
    use crate::paths::Count;
    let mut alts = Vec::new();
    let mut flat = vec![count];
    while let Some(c) = flat.pop() {
        match c {
            Count::Or(subs) => flat.extend(subs.into_iter().rev()),
            other => alts.push(other),
        }
    }
    let parts: Vec<String> = alts
        .into_iter()
        .map(summary_simplify)
        .filter(|c| !matches!(c, Count::Const(false)))
        .map(|c| summary_path(&c, letters))
        .collect();
    if parts.is_empty() {
        "nobody".to_owned()
    } else {
        parts.join("; ")
    }
}

/// Spec §7 `address` (batch 1 build review r1 I-1): one path of the
/// summary simplified, from its innermost parts out, so that its words never
/// state a stronger condition than the script. A part that needs nothing (a
/// `1`, a lock that `open` set, an `and` whose parts all need nothing, an
/// `or` one of whose parts needs nothing, a `thresh(k, …)` with k or more
/// parts that need nothing) becomes `Const(true)`; an `and` drops its
/// `Const(true)` parts; a `thresh(k, …)` with m of them, m < k, drops them
/// and becomes a `thresh(k − m, …)` of the rest; an `and` or a `thresh` left
/// with one part is that part; a `0` is left as it is. Afterwards the path
/// is `Const(true)`, or it holds no `Const(true)` and no lock that `open`
/// set. Miniscript keeps 1 ≤ k ≤ n, so a `thresh` left with one part has
/// k − m = 1.
fn summary_simplify(c: crate::paths::Count) -> crate::paths::Count {
    use crate::paths::Count;
    match c {
        Count::Lock { lock, .. } if lock.origin == LockOrigin::Open => Count::Const(true),
        Count::And(subs) => {
            let mut rest: Vec<Count> = subs
                .into_iter()
                .map(summary_simplify)
                .filter(|x| !matches!(x, Count::Const(true)))
                .collect();
            match rest.len() {
                0 => Count::Const(true),
                1 => rest.remove(0),
                _ => Count::And(rest),
            }
        }
        Count::Or(subs) => {
            let subs: Vec<Count> = subs.into_iter().map(summary_simplify).collect();
            if subs.iter().any(|x| matches!(x, Count::Const(true))) {
                Count::Const(true)
            } else {
                Count::Or(subs)
            }
        }
        Count::Thresh { k, subs } => {
            let subs: Vec<Count> = subs.into_iter().map(summary_simplify).collect();
            let m = subs
                .iter()
                .filter(|x| matches!(x, Count::Const(true)))
                .count();
            if m >= k {
                return Count::Const(true);
            }
            let mut rest: Vec<Count> = subs
                .into_iter()
                .filter(|x| !matches!(x, Count::Const(true)))
                .collect();
            if rest.len() == 1 {
                rest.remove(0)
            } else {
                Count::Thresh {
                    k: k - m,
                    subs: rest,
                }
            }
        }
        other => other,
    }
}

/// One path of the summary: its words, after "anyone" when it holds no
/// key, hash or `0`, then " now" when it holds no lock but `open`'s.
fn summary_path(c: &crate::paths::Count, letters: &[u8]) -> String {
    let w = summary_words(c, letters);
    let mut out = if summary_has_signer(c) {
        w
    } else if w.is_empty() {
        "anyone".to_owned()
    } else {
        format!("anyone {w}")
    };
    if !summary_has_lock(c) {
        out.push_str(" now");
    }
    out
}

/// Whether `c` holds a lock that `open` did not set.
fn summary_has_lock(c: &crate::paths::Count) -> bool {
    use crate::paths::Count;
    match c {
        Count::Lock { lock, .. } => lock.origin != LockOrigin::Open,
        Count::And(v) | Count::Or(v) | Count::Thresh { subs: v, .. } => {
            v.iter().any(summary_has_lock)
        }
        Count::Key(_) | Count::Multi { .. } | Count::Const(_) | Count::Hash => false,
    }
}

/// Whether `c` holds a key, a hash or a `0` (something other than locks
/// and `1`s).
fn summary_has_signer(c: &crate::paths::Count) -> bool {
    use crate::paths::Count;
    match c {
        Count::Key(_) | Count::Multi { .. } | Count::Hash | Count::Const(false) => true,
        Count::And(v) | Count::Or(v) | Count::Thresh { subs: v, .. } => {
            v.iter().any(summary_has_signer)
        }
        Count::Const(true) | Count::Lock { .. } => false,
    }
}

/// A part of a summary path in words (spec §7 `address`, batch 1). After
/// [`summary_simplify`], a `Const(true)` or a lock that `open` set is
/// reached only as a whole path. A `"<k> of"` list is in braces
/// ([`list_words`]); each part of an `and`, an `or` or a list goes through
/// [`summary_part`] (batch 1 build review r2 K-2, set braces).
fn summary_words(c: &crate::paths::Count, letters: &[u8]) -> String {
    use crate::paths::Count;
    let parts = |v: &[&Count], within: Within| -> Vec<String> {
        v.iter()
            .map(|x| summary_part(x, letters, within))
            .filter(|t| !t.is_empty())
            .collect()
    };
    match c {
        Count::Key(k) => seat_letter(letters, *k),
        Count::Multi { k, keys } => {
            let keys: Vec<String> = keys.iter().map(|x| seat_letter(letters, *x)).collect();
            list_words(*k, &keys)
        }
        Count::Thresh { k, subs } => {
            list_words(*k, &parts(&subs.iter().collect::<Vec<_>>(), Within::List))
        }
        Count::Const(true) => String::new(),
        Count::Const(false) => "nobody".to_owned(),
        Count::Hash => "a hash preimage".to_owned(),
        Count::Lock { lock, .. } if lock.origin == LockOrigin::Open => String::new(),
        Count::Lock { lock, .. } => summary_lock(lock),
        Count::And(subs) => {
            let (locks, rest): (Vec<&Count>, Vec<&Count>) =
                subs.iter().partition(|x| matches!(x, Count::Lock { .. }));
            and_words(&parts(&rest, Within::And), &parts(&locks, Within::And))
        }
        Count::Or(subs) => parts(&subs.iter().collect::<Vec<_>>(), Within::Or).join(" or "),
    }
}

/// Where a part of a path stands (spec §7 `address`, *Lists and groups*):
/// within an `and` form, within an `or` form, or as a member of a
/// `"<k> of"` list.
#[derive(Clone, Copy)]
enum Within {
    And,
    Or,
    List,
}

/// Whether a part is written in parentheses where it stands (spec §7
/// `address`, *Lists and groups*; owner rulings 2026-10-12, set braces): an
/// `or` within an `and`, an `and` (one with locks included) within an `or`,
/// and an `and` or an `or` as a list's member. A `"<k> of"` list is in
/// braces instead, and an `and` within an `and` or an `or` within an `or` reads one
/// way, so neither is; nor is a key, a hash, a `0`, a `1` or a lock.
fn grouped(c: &crate::paths::Count, within: Within) -> bool {
    use crate::paths::Count;
    match c {
        Count::Or(_) => matches!(within, Within::And | Within::List),
        Count::And(_) => matches!(within, Within::Or | Within::List),
        _ => false,
    }
}

/// A part of a summary path in words where it stands: in parentheses when
/// [`grouped`] says so. Words that are empty are left as they are.
fn summary_part(c: &crate::paths::Count, letters: &[u8], within: Within) -> String {
    let w = summary_words(c, letters);
    if grouped(c, within) && !w.is_empty() {
        format!("({w})")
    } else {
        w
    }
}

/// A part of a row-paths path ([`count_words`]) in words where it stands,
/// by the same rule as [`summary_part`].
fn count_part(c: &crate::paths::Count, letters: &[u8], tip: Tip, within: Within) -> String {
    let w = count_words(c, letters, tip);
    if grouped(c, within) && !w.is_empty() {
        format!("({w})")
    } else {
        w
    }
}

/// A `"<k> of"` list in words (spec §7 `address`, *Lists and groups*): its
/// members in braces, joined by ", " alone, `"<k> of {<m>, <m>, …}"`.
fn list_words(k: usize, members: &[String]) -> String {
    format!("{k} of {{{}}}", members.join(", "))
}

/// An `and` form in words: its parts other than locks joined by " and ",
/// then, after a space, its locks joined by " and " (spec §7 `address`,
/// *A path in words*).
fn and_words(rest: &[String], locks: &[String]) -> String {
    match (rest.is_empty(), locks.is_empty()) {
        (_, true) => rest.join(" and "),
        (true, false) => locks.join(" and "),
        (false, false) => format!("{} {}", rest.join(" and "), locks.join(" and ")),
    }
}

/// A lock of a summary path: its value in the member's script, in prose
/// (thousands separators).
fn summary_lock(l: &crate::paths::PathLock) -> String {
    match l.kind {
        LockKind::Height => format!("after height {}", tip::fmt_int(i128::from(l.value))),
        LockKind::Time => format!(
            "after time {} ({})",
            tip::fmt_int(i128::from(l.value)),
            tip::format_date(l.value)
        ),
        LockKind::Blocks => format!(
            "{} after each deposit confirms",
            blocks_wait_text(i128::from(l.value))
        ),
        LockKind::Seconds => format!(
            "{} after each deposit confirms",
            tip::count_noun(i128::from(l.value) * 512, "second")
        ),
    }
}

/// The paths of slot 0 at epoch e that spend now or within the short-delay
/// threshold of a deposit at the tip, and which of them member (e, s)
/// locks (it opens later than the threshold there) or switches off (spec §7
/// `address`, r31 M-4).
fn locked_here(ev: &Evaluator, e: u64, s: usize, tip: Tip) -> Result<Vec<BTreeSet<u8>>, Error> {
    use crate::hot::{Tie, opens_soon};
    let slot0 = ev.reference_paths(e)?;
    let here = ev.member_paths(e, s)?;
    let mut out = Vec::new();
    for p0 in &slot0 {
        if opens_soon(p0, tip, Tie::Closed).is_none() {
            continue;
        }
        let kept = here
            .iter()
            .find(|p| p.leaves == p0.leaves)
            .is_some_and(|p| opens_soon(p, tip, Tie::Closed).is_some());
        if !kept && !out.contains(&p0.keys) {
            out.push(p0.keys.clone());
        }
    }
    Ok(out)
}

/// The card and network a printed `mr current` command repeats (spec §7
/// `address`: "this card's strings, `--network` off mainnet"; the build
/// prints `--network` always, below).
#[derive(Debug, Clone, Copy)]
pub struct CardCall<'a> {
    /// The card's canonical strings (separators dropped, lower case), never
    /// the arguments as typed, so the command runs as printed.
    pub strings: &'a [String],
    /// The run's network.
    pub network: Network,
    /// The run's `--min-lead` as given, when other than `mr current`'s
    /// default of 30 days (spec PR 24 review r1 M-4): `address`'s and
    /// `member`'s whole days, `current`'s own text (`36h` stays `36h`, so
    /// the printed command never offers a lead below it; xhigh review s6
    /// M-2).
    pub min_lead: Option<&'a str>,
    /// Whether the run was given `--accept-tip` (`mr current` runs the same
    /// tip check; review r1 M-4).
    pub accept_tip: bool,
    /// The run's shape on a card with two or more shapes (plan D9 (a): the
    /// printed command carries `--shape k`); `None` on a one-shape card.
    pub shape: Option<usize>,
    /// The canonical strings of every other card of this card's set the run
    /// was given ([`crate::chain::set_peers`]), in run order; empty unless
    /// that set has an addendum among the cards given. `current` reads one
    /// set-wide e_hi from them (spec §7 *Recovery*), so the printed command
    /// ends with each as `--card` (spec §5d *`export` on a chain*).
    pub chain: &'a [Vec<String>],
}

/// The `mr current` command of row `slot` (spec §7 `address`, journeys r3
/// M-r): this card's strings, `--network`, the `--height` and `--time`
/// given and `--slot` set to that row, with only the lead left open, as
/// `--lead L`, in `mr current`'s synopsis order. `--network` is printed on
/// every network, mainnet included (spec §7 `address`, E51 items 9, 10
/// review r1 choice (c), replacing "off mainnet": a printed command runs as
/// printed whatever the default; as every other printed command does).
/// The spec PR 24 erratum adds,
/// after `--slot` in the synopsis order, the run's `--min-lead` when it is
/// not the default and its `--accept-tip`, so `mr current` answers at the
/// run's lead and passes the same tip check (spec PR 24 review r1 M-4);
/// then, on a set with an addendum among the cards given, `--card` with
/// each other card of that set given ([`CardCall::chain`], spec §5d).
pub fn current_command(call: &CardCall<'_>, tip: Tip, slot: usize) -> String {
    let mut tail = String::new();
    if let Some(m) = call.min_lead {
        tail.push_str(&format!(" --min-lead {m}"));
    }
    if call.accept_tip {
        tail.push_str(" --accept-tip");
    }
    if !call.chain.is_empty() {
        tail.push(' ');
        tail.push_str(&crate::chain_text::chain_cards(call.chain));
    }
    format!(
        "`mr current {}{} --network {} --height {} --time {} --lead L --slot {slot}{tail}`",
        call.strings.join(" "),
        call.shape
            .map_or(String::new(), |k| format!(" --shape {k}")),
        call.network,
        tip.height,
        tip.time
    )
}

/// Spec §7 `address`: what the open refusal at a row other than 0 adds, for
/// each path the row locks or switches off that is open at slot 0: "if you
/// are migrating: this row locked or switched off the path of \<keys\>; …;
/// take that row's epoch from `mr current …`", and the card's rows that
/// qualify (not open at the tip, and keeping that path locked or `off`),
/// each with its own `mr current` command ([`current_command`], spec PR
/// 24), one indented line per row under the list.
pub fn migrating_lines(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    call: &CardCall<'_>,
) -> Result<Vec<String>, Error> {
    if s == 0 {
        return Ok(Vec::new());
    }
    // Past slot 0's last valid epoch E_0 slot 0 has no member, so "at slot 0
    // that path spends" would be false: no migrating lines and no rows
    // (spec PR 64 item (7), §7 `address`; review r246 M-3).
    if ev.last_valid_epoch(0).is_some_and(|e0| e > e0) {
        return Ok(Vec::new());
    }
    let named = locked_here(ev, e, s, tip)?;
    let mut out = Vec::new();
    for keys in &named {
        let k = crate::paths::keys_text(keys);
        out.push(format!(
            "if you are migrating: this row locked or switched off the path of {k}; at slot 0 \
             that path spends: keep these funds off slot 0 by moving them to a row that is not \
             open and keeps the path of {k} locked or `off` (a marked row qualifies only if it \
             does), or to a card on which none of {k} fills a seat; take that row's epoch from \
             `mr current …`"
        ));
    }
    if named.is_empty() {
        return Ok(out);
    }
    let mut rows: Vec<usize> = Vec::new();
    for r in 1..ev.slot_count() {
        if r == s || ev.slot_refusal(r).is_some() || !ev.member_valid(e, r) {
            continue;
        }
        if !guard::open_at_tip(ev, e, r, tip)?.is_empty() {
            continue;
        }
        let locked = locked_here(ev, e, r, tip)?;
        if named.iter().all(|k| locked.contains(k)) {
            rows.push(r);
        }
    }
    if !rows.is_empty() {
        let list: Vec<String> = rows.iter().map(usize::to_string).collect();
        out.push(format!("rows that qualify: {}", list.join(", ")));
        for &r in &rows {
            out.push(format!("  row {r}: {}", current_command(call, tip, r)));
        }
    }
    Ok(out)
}
