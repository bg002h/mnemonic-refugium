//! The guardrails (spec §6 "Guardrails", the §4/§5/§5a policy rules they
//! share with the writer; plan M9).
//!
//! **One function per guardrail**, each returning a [`Verdict`]: its outcome
//! (pass, warn, refuse), the lines it prints, and its override flag
//! ([`Guard::flag`]). A caller that was given the flag applies it with
//! [`Verdict::apply`], which then also returns what the override prints.
//! Rules with no override (the member row check, the duplicate-row rule, a
//! row that leaves epoch 0 invalid, a slot that ends before the first
//! receivable epoch) are plain [`Error`]s from [`crate::rows::writer_table`]
//! and [`writer_policy`].
//!
//! The comparisons of paths use [`crate::paths`]: exact integers, a tie "not
//! before", and over a range of deposits the exact decision of spec §6. The
//! open, reorder and far-lock tests (and the consented print) take every
//! block conversion on both sides at one common rate ρ and hold when they
//! hold for some ρ in [540, 660] s (spec §6, errata E28 folded), each
//! decided by the region rule ([`crate::paths::span`]); on the time axis the
//! open test's short-delay threshold is 2016 · ρ ([`threshold_piece`]). The
//! lock-up window and the dates keep §6's per-side rates. **Nothing here reads a clock**:
//! every function that needs the tip takes it.
//!
//! The CLI flags themselves are M11-M13's (FOLLOWUPS `mr-m11-m13-guard-flags`).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

use md_codec::tag::Tag;
use md_codec::tree::{Body, Node};

use crate::eval::{EpochAxis, Evaluator, Lead, Row, ScriptSize, Tip, member_analysis};
use crate::header::{OwnMark, SlotTable};
use crate::paths::{
    Axis, Cons, LockKind, LockOrigin, Opening, Path, PathLock, Piece, Quorum, Rat, Rate, axis_of,
    correspond, decision_points, extent, keys_text, le, lock_piece, lt, max_at, max_gap, opening,
    pieces, removed, span, span_any, tip_on, tree_paths,
};
use crate::rows::Preset;
use crate::tree::{
    self, AbsKind, AfterVal, EBody, ENode, Ids, Lock, LockValues, RelKind, render_display,
};
use crate::walk::Walk;
use crate::{Error, cost, par, tip};

// ---- constants (spec §4, §6, §7) --------------------------------------------

/// The short-delay threshold in blocks (spec §6: "about two weeks: **2016
/// blocks**").
pub const SHORT_DELAY_BLOCKS: i128 = 2016;

/// The far-lock threshold in blocks (spec §6: "239,073 blocks or more (5
/// years at 11 minutes …)").
pub const FAR_LOCK_BLOCKS: i128 = 239_073;

/// The far-lock threshold in seconds (spec §6: "or 157,788,000 s or more").
pub const FAR_LOCK_SECONDS: i128 = 157_788_000;

/// The minimum delta in blocks (spec §4: "A delta below **16,384 blocks**").
pub const MIN_DELTA_BLOCKS: u32 = 16_384;

/// The minimum delta in seconds (spec §4: "or **9,830,400 s** for time
/// locks").
pub const MIN_DELTA_SECONDS: u32 = 9_830_400;

/// The suggested delta in blocks (spec §4 P: "suggest 52,560 blocks", one
/// year at the default; W-14 stage 2, before it 65,536).
pub const SUGGESTED_DELTA_BLOCKS: u32 = 52_560;

/// The suggested delta in seconds (spec §4 P: "(or 31,536,000 s)", 365
/// days).
pub const SUGGESTED_DELTA_SECONDS: u32 = 31_536_000;

/// The horizon when the card carries none (spec §3, §7: "10 years").
pub const DEFAULT_HORIZON_YEARS: u32 = 10;

/// Blocks per year of horizon: 365.25 days at 9 minutes per block (spec §7:
/// "58,440 blocks a year").
pub const BLOCKS_PER_YEAR: i128 = 58_440;

/// Seconds per year of horizon (365.25 days).
pub const SECONDS_PER_YEAR: i128 = 31_557_600;

/// The heir's margin in blocks (spec §7: "plus 28,800 for the 180 days").
pub const MARGIN_BLOCKS: i128 = 28_800;

/// The heir's margin in seconds (180 days).
pub const MARGIN_SECONDS: i128 = 180 * 86_400;

/// The most epochs a range test walks for one row (a bound on work; above
/// it the writer refuses with [`Error::GuardRangeTooLarge`], and the
/// decode-time consent warning says it did not check; errata E26).
pub const MAX_GUARD_EPOCHS: u64 = 100_000;

impl Lead {
    /// `--min-lead` of `days` days: that many seconds, and for a height lock
    /// that many seconds divided by 600, rounded up to whole blocks (spec §6:
    /// "`--min-lead`, a number of days, applies to a height lock as that many
    /// seconds divided by 600, rounded up").
    pub fn from_days(days: u32) -> Lead {
        let seconds = i64::from(days) * 86_400;
        Lead {
            blocks: (seconds + 599) / 600,
            seconds,
        }
    }
}

// ---- verdicts ---------------------------------------------------------------

/// Which verb runs a writer-side test (spec §5: "For `upgrade` … every check
/// that §5a and §6 run at the first receivable epoch also runs at epoch 0",
/// except §6's open, reorder, far-lock and lock-up window tests on rows of
/// slot 1 and up).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    /// `create`.
    Create,
    /// `upgrade`.
    Upgrade,
}

/// The tip, the lead and the verb of a `create` or `upgrade` run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ctx {
    /// The tip (`--height`, `--time`).
    pub tip: Tip,
    /// `--min-lead`.
    pub lead: Lead,
    /// The verb.
    pub verb: Verb,
    /// The card's horizon in years (the horizon field, else
    /// [`DEFAULT_HORIZON_YEARS`]): the reorder and lock-up window sweeps
    /// stop at each row's last checked epoch, min(E_s, max(e_f, e₂)), e₂
    /// being [`e_hi`] at the tip with twice this horizon (spec §6 "How far
    /// `create` checks"; [`sweep_cap`]).
    pub horizon_years: u32,
    /// `--check-all-epochs`: the reorder and lock-up window sweeps run to
    /// each row's last valid epoch E_s.
    pub check_all_epochs: bool,
}

/// A verdict's outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing to refuse (its lines are still printed).
    Pass,
    /// A warning: never refuses.
    Warn,
    /// A refusal, unless the override flag is given.
    Refuse,
}

/// The guardrails and warnings of spec §6 (and the §4/§5/§7 rules that name
/// an override).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Guard {
    /// The open test (`--open-slot`).
    Open,
    /// A lock clamped at its minimum by a shift, to-deadline or add-deadline
    /// (`--accept-clamped`).
    Clamped,
    /// The reorder test (`--reorder-slot`).
    Reorder,
    /// Lock-up slots (`--lockup-slot`).
    Lockup,
    /// The lock-up window (`--lockup-no-window`).
    LockupWindow,
    /// Far locks (`--far-slot`).
    FarLock,
    /// Deadlines (`--accept-deadline`).
    Deadline,
    /// Members beyond the heir's default scan (`--beyond-horizon`).
    BeyondHorizon,
    /// A slot or time delta that cannot cover the horizon
    /// (`--accept-set-end`).
    SetEnd,
    /// A delta below the minimum (`--small-delta`).
    MinDelta,
    /// An anchor before the tip or beyond the horizon (`--accept-anchor`).
    AnchorRange,
    /// A path whose earliest estimated opening is in 2046 or later
    /// (`--accept-late-unlock`; W-14 stage 2, errata E62 item 12). The tier
    /// after 2140 has no flag: [`past_2140_refusal`].
    LateUnlock,
    /// The tip check (`--accept-tip`).
    Tip,
    /// The minimum deposit (a warning).
    MinDeposit,
    /// Unlocked paths a row locks (a warning).
    UnlockedPath,
    /// A template `older()` under the short-delay threshold (a warning).
    TemplateShortOlder,
    /// Every path of slot 0 waits for a date two years or more ahead (a
    /// warning; FIX_pq_protect_v0_1 M1).
    EveryPathDated,
    /// Every set with an epoch axis ends (a warning).
    SetEndWarning,
    /// A consent bit this release finds never open (a warning).
    UnneededConsent,
    /// Owner policy met by a recovery verb (a warning).
    RecoveryPolicy,
}

impl Guard {
    /// The override flag, for a guardrail that refuses.
    pub fn flag(self) -> Option<&'static str> {
        Some(match self {
            Guard::Open => "--open-slot",
            Guard::Clamped => "--accept-clamped",
            Guard::Reorder => "--reorder-slot",
            Guard::Lockup => "--lockup-slot",
            Guard::LockupWindow => "--lockup-no-window",
            Guard::FarLock => "--far-slot",
            Guard::Deadline => "--accept-deadline",
            Guard::BeyondHorizon => "--beyond-horizon",
            Guard::SetEnd => "--accept-set-end",
            Guard::MinDelta => "--small-delta",
            Guard::AnchorRange => "--accept-anchor",
            Guard::LateUnlock => "--accept-late-unlock",
            Guard::Tip => "--accept-tip",
            Guard::MinDeposit
            | Guard::UnlockedPath
            | Guard::TemplateShortOlder
            | Guard::EveryPathDated
            | Guard::SetEndWarning
            | Guard::UnneededConsent
            | Guard::RecoveryPolicy => return None,
        })
    }

    /// Why the guardrail exists (spec §6: "Every refusal below names its
    /// override flag and prints why it exists").
    pub fn why(self) -> &'static str {
        match self {
            Guard::Open => "in an open member some key can spend sooner than the template allows",
            Guard::Clamped => {
                "a lock clamped at its minimum opens at once, which the row's numbers do not show"
            }
            Guard::Reorder => {
                "a path that opens before the one that opened first at slot 0 can spend the \
                 funds before the path the template put first"
            }
            Guard::Lockup => "coins received there cannot move early by any path",
            Guard::LockupWindow => {
                "otherwise the owner has no window to migrate before the heirs can"
            }
            Guard::FarLock => "a mistyped shift or deadline would lock the heirs out for decades",
            Guard::Deadline => "a deadline already past or this close protects nothing",
            Guard::BeyondHorizon => "an heir's default scan does not reach this member",
            Guard::SetEnd => "funds received after the set ends need a new set to leave by",
            Guard::MinDelta => "a small delta makes the heir's scan many epochs long",
            Guard::AnchorRange => "a mistyped anchor would put every swapped deadline decades out",
            Guard::LateUnlock => LATE_UNLOCK_WHY,
            Guard::Tip => "a wrong tip moves every deadline and date the tool prints",
            Guard::MinDeposit => "a deposit too small to migrate is left in its relict",
            Guard::UnlockedPath => {
                "at slot 0 and every slot that does not lock it, that path spends at any time"
            }
            Guard::TemplateShortOlder => "slot 0 carries the template's older() as written",
            Guard::EveryPathDated => "coins received there cannot move before the first date",
            Guard::SetEndWarning => "every set with an epoch axis ends",
            Guard::UnneededConsent => "no release of this version writes that bit when it agrees",
            Guard::RecoveryPolicy => "recovery derives every member it can",
        }
    }

    /// The guardrail's name.
    pub fn name(self) -> &'static str {
        match self {
            Guard::Open => "open",
            Guard::Clamped => "clamped",
            Guard::Reorder => "reorder",
            Guard::Lockup => "lock-up",
            Guard::LockupWindow => "lock-up window",
            Guard::FarLock => "far lock",
            Guard::Deadline => "deadline",
            Guard::BeyondHorizon => "beyond horizon",
            Guard::SetEnd => "set end",
            Guard::MinDelta => "minimum delta",
            Guard::AnchorRange => "anchor range",
            Guard::LateUnlock => "late unlock",
            Guard::Tip => "tip",
            Guard::MinDeposit => "minimum deposit",
            Guard::UnlockedPath => "unlocked path",
            Guard::TemplateShortOlder => "template short older",
            Guard::EveryPathDated => "every path dated",
            Guard::SetEndWarning => "set end warning",
            Guard::UnneededConsent => "unneeded consent",
            Guard::RecoveryPolicy => "recovery policy",
        }
    }
}

/// A guardrail's verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// The guardrail.
    pub guard: Guard,
    /// Its outcome.
    pub outcome: Outcome,
    /// What it prints (the verdict, a warning, or the refusal's body).
    pub lines: Vec<String>,
    /// What it prints in addition when its override flag is given.
    pub on_override: Vec<String>,
    /// What it prints first, before [`Verdict::lines`], when its override
    /// flag is given (the hand-out reorder's at-tip line, spec §6).
    pub override_first: Vec<String>,
    /// What its refusal adds after [`Verdict::lines`], and nothing prints
    /// when its override flag is given (the hand-out reorder's "give
    /// `--reorder-slot` to hand it out", spec §6).
    pub refusal_only: Vec<String>,
}

impl Verdict {
    /// A verdict with no override print.
    pub fn new(guard: Guard, outcome: Outcome, lines: Vec<String>) -> Verdict {
        Verdict {
            guard,
            outcome,
            lines,
            on_override: Vec::new(),
            override_first: Vec::new(),
            refusal_only: Vec::new(),
        }
    }

    /// The override flag ([`Guard::flag`]).
    pub fn flag(&self) -> Option<&'static str> {
        self.guard.flag()
    }

    /// Whether it refuses without its flag.
    pub fn refuses(&self) -> bool {
        self.outcome == Outcome::Refuse
    }

    /// The refusal's whole text: its lines, then why the guardrail exists and
    /// the flag that overrides it.
    pub fn refusal_text(&self) -> String {
        let mut out = self
            .lines
            .iter()
            .chain(&self.refusal_only)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        out.push_str(&format!("\nwhy: {}", self.guard.why()));
        if let Some(flag) = self.flag() {
            out.push_str(&format!("\noverride: {flag}"));
        }
        out
    }

    /// The verdict with its flag given (`flag_given`) or not: a refusal
    /// without the flag is [`Error::Guardrail`]; otherwise the lines to print
    /// (a refusal overridden adds [`Verdict::on_override`]).
    pub fn apply(&self, flag_given: bool) -> Result<Vec<String>, Error> {
        match (self.outcome, self.flag()) {
            (Outcome::Refuse, Some(flag)) if !flag_given => Err(Error::Guardrail {
                guard: self.guard.name(),
                flag,
                text: self.refusal_text(),
            }),
            (Outcome::Refuse, _) => {
                let mut out = self.override_first.clone();
                out.extend(self.lines.iter().cloned());
                out.extend(self.on_override.iter().cloned());
                Ok(out)
            }
            _ => Ok(self.lines.clone()),
        }
    }
}

// ---- the member row check (spec §5a "Rows must yield valid members") --------

/// Whether an md1 tree has a `sortedmulti` or `sortedmulti_a` other than as
/// the whole of a `wsh()` / `sh()` body or of a tap leaf (spec §5a: "The row
/// check below also refuses (P), as a backstop").
pub fn sorted_fragment_misplaced(tree: &Node) -> bool {
    fn go(n: &Node, allowed: bool) -> bool {
        if matches!(n.tag, Tag::SortedMulti | Tag::SortedMultiA) {
            return !allowed;
        }
        let whole = matches!(n.tag, Tag::Wsh | Tag::Sh | Tag::TapTree);
        match &n.body {
            Body::Children(c) => c.iter().any(|x| go(x, whole)),
            Body::Variable { children, .. } => children.iter().any(|x| go(x, false)),
            Body::Tr { tree, .. } => tree.as_deref().is_some_and(|t| go(t, true)),
            _ => false,
        }
    }
    go(tree, false)
}

/// The member row check of one md1 tree (spec §5a, §4): an unspendable
/// key-path-only `tr()` has no spending path ([`Error::NoSpendingPath`]); a
/// path with both a height and a time `after()`, or both a block and a time
/// `older()` ([`Error::RowCreatesMix`]); a misplaced sorted fragment, a type
/// error, or a member rust-miniscript's `sanity_check` refuses (malleable,
/// a path with no signature, resource limits, repeated keys:
/// [`Error::RowCheck`]). A bare `sh()` body other than a plain `pk`,
/// `pkh`, `multi` or `sortedmulti` comes first ([`Error::BareShBody`]).
pub fn check_member_tree(tree: &Node, slot: usize, epoch: u64) -> Result<(), Error> {
    // A bare `sh()` body Core does not parse, first among the causes (spec
    // §5a, build readings of PRs 48 and 49, item 10): the slot's own
    // refusal, the same at every epoch.
    if crate::eval::bare_sh_refused(tree) {
        return Err(Error::BareShBody { slot });
    }
    let mut ids = Ids(0);
    let e = crate::tree::from_md1(tree, &mut ids)?;
    let value = |k: AbsKind, v: AfterVal| match v {
        AfterVal::Template { h, .. } => i64::from(h),
        _ => k.minimum(),
    };
    let paths = tree_paths(&e, u32::MAX, &BTreeSet::new(), &value)?;
    if paths.is_empty() {
        return Err(Error::NoSpendingPath { slot });
    }
    let has = |p: &Path, k: LockKind| p.locks.iter().any(|l| l.kind == k);
    if paths.iter().any(|p| {
        (has(p, LockKind::Height) && has(p, LockKind::Time))
            || (has(p, LockKind::Blocks) && has(p, LockKind::Seconds))
    }) {
        return Err(Error::RowCreatesMix { slot, epoch });
    }
    let refuse = |reason: String| Error::RowCheck {
        slot,
        epoch,
        reason,
    };
    if sorted_fragment_misplaced(tree) {
        return Err(refuse(
            "a sortedmulti or sortedmulti_a other than as the whole of a wsh() / sh() body or \
             of a tap leaf"
                .to_owned(),
        ));
    }
    let a = member_analysis(tree);
    match a.size_kind {
        Some(ScriptSize::P2sh) => return Err(Error::RowScriptSizeP2sh { slot, epoch }),
        Some(ScriptSize::P2wsh) => return Err(Error::RowScriptSize { slot, epoch }),
        None => {}
    }
    if let Some(t) = a.type_error {
        return Err(refuse(format!("not well-typed: {t}")));
    }
    if let Some(t) = a.sanity_error {
        return Err(refuse(format!("not sane miniscript: {t}")));
    }
    Ok(())
}

/// Slot s's own refusal for a bare `sh()` body that is not a plain `pk`,
/// `pkh`, `multi` or `sortedmulti` (spec §5a), checked once per slot on its
/// md1 tree, slot 0 (the template) included: [`Error::BareShBody`], or
/// `None`.
pub fn bare_sh_slot(ev: &Evaluator, s: usize) -> Option<Error> {
    let tree = ev.shape_tree(s).ok()?;
    crate::eval::bare_sh_refused_working(tree).then_some(Error::BareShBody { slot: s })
}

/// The row check of slot s at each of `epochs` (spec §5a: "at epoch 0, at the
/// first receivable epoch and at its slot's last valid epoch E_s"). It judges
/// the member's **checked form** (spec §5a "Cheapest form of an added
/// lock"); a written form that then fails where the checked form passed is
/// an implementation error ([`Error::WrittenFormInvalid`], r147 I-2), never
/// a refusal of the row.
pub fn row_check(ev: &Evaluator, s: usize, epochs: &[u64]) -> Result<(), Error> {
    for &e in epochs {
        let m = ev.member(e, s)?;
        if !m.valid {
            return Err(Error::InvalidMember { epoch: e, slot: s });
        }
        check_member_tree(m.checked_tree()?, s, e)?;
        if m.checked_script() != m.script {
            check_member_tree(m.tree()?, s, e).map_err(|err| Error::WrittenFormInvalid {
                epoch: e,
                slot: s,
                reason: err.to_string(),
            })?;
        }
    }
    Ok(())
}

/// The duplicate-row rule (spec §5a: "a row that produces the same written
/// script as slot 0 or as another row at every epoch"; `classic` excepted,
/// which the caller says), judged on each slot's written form (spec §5a
/// "Cheapest form of an added lock", r147 M-5). Two slots are the same when their symbolic scripts agree
/// (the same functions of the epoch), or when their actual, clamped scripts
/// agree at every epoch: checked at the epochs where a clamp can begin or
/// end and one past each (between them every value is affine in e, so two
/// scripts equal at two consecutive epochs of a piece are equal on it). The
/// first duplicate is refused ([`Error::DuplicateRow`]).
pub fn duplicate_rows(ev: &Evaluator) -> Result<(), Error> {
    let mut trees: Vec<(usize, &ENode)> = Vec::new();
    for s in 0..ev.slot_count() {
        if let Ok(tree) = ev.written_tree(s) {
            trees.push((s, tree));
        }
    }
    let checkpoints = clamp_checkpoints(ev, trees.iter().map(|(_, t)| *t));
    let mut seen: Vec<(usize, SlotScripts)> = Vec::new();
    for (s, tree) in trees {
        let key = (
            render_display(tree, &Symbolic { ev, e: 0 }),
            render_display(tree, &Symbolic { ev, e: 1 }),
        );
        let actual: Option<Vec<String>> = checkpoints.as_ref().map(|pts| {
            pts.iter()
                .map(|&e| render_display(tree, &Actual { ev, e }))
                .collect()
        });
        if let Some((same_as, _)) = seen
            .iter()
            .find(|(_, x)| x.symbolic == key || (x.actual.is_some() && x.actual == actual))
        {
            return Err(Error::DuplicateRow {
                slot: s,
                same_as: *same_as,
            });
        }
        seen.push((
            s,
            SlotScripts {
                symbolic: key,
                actual,
            },
        ));
    }
    Ok(())
}

/// A slot's scripts for the duplicate-row rule: symbolic at epochs 0 and 1,
/// and actual at the clamp checkpoints.
struct SlotScripts {
    symbolic: (String, String),
    actual: Option<Vec<String>>,
}

/// The epochs at which the duplicate-row rule compares clamped scripts:
/// 0, 1 and, for each `after()` of any slot that is clamped at some epoch,
/// the epoch b where its clamp ends with b − 1 and b + 1; clipped to the
/// existing epochs. `None` when no `after()` is ever clamped (the symbolic
/// comparison is then exact).
fn clamp_checkpoints<'a>(
    ev: &Evaluator,
    trees: impl Iterator<Item = &'a ENode>,
) -> Option<BTreeSet<u64>> {
    fn afters(n: &ENode, out: &mut Vec<(AbsKind, AfterVal)>) {
        if let EBody::Lock(Lock::After { kind, val }) = n.body {
            out.push((kind, val));
        }
        for c in n.children() {
            afters(c, out);
        }
    }
    let last = ev.last_existing_epoch()?;
    let mut locks = Vec::new();
    for t in trees {
        afters(t, &mut locks);
    }
    let mut pts = BTreeSet::new();
    for (kind, val) in locks {
        let u0 = i128::from(ev.after_unclamped(kind, val, 0));
        let min = i128::from(kind.minimum());
        if u0 >= min {
            continue;
        }
        let d = i128::from(ev.delta(kind).unwrap_or(0));
        let b = if d > 0 {
            (min - u0 + d - 1).div_euclid(d)
        } else {
            i128::from(last) + 1
        };
        for x in [b - 1, b, b + 1] {
            if let Ok(x) = u64::try_from(x) {
                pts.insert(x);
            }
        }
    }
    if pts.is_empty() {
        return None;
    }
    pts.insert(0);
    pts.insert(1);
    Some(pts.into_iter().filter(|&e| e <= last).collect())
}

/// Actual lock values at epoch e (clamped by the renderer): the scripts the
/// member writes.
struct Actual<'a> {
    ev: &'a Evaluator,
    e: u64,
}

impl LockValues for Actual<'_> {
    fn after_value(&self, kind: AbsKind, val: AfterVal) -> i64 {
        self.ev.after_unclamped(kind, val, self.e)
    }
}

/// The tip-free policy of `create` and `upgrade` over a table (called by
/// [`crate::rows::writer_table`]): per slot 1 … S − 1, epoch 0 valid
/// ([`Error::Epoch0Invalid`]), then the row check at epoch 0 and at E_s;
/// then the duplicate-row rule unless the table is `classic`. Slot 0, the
/// template as written, takes the row check alone, first: its bare `sh()`
/// body and an invalid epoch 0 have refusals of their own.
pub fn writer_rows_check(ev: &Evaluator, table: &SlotTable) -> Result<(), Error> {
    if bare_sh_slot(ev, 0).is_none() && ev.member_valid(0, 0) {
        row_check(ev, 0, &writer_epochs(ev, 0))?;
    }
    for s in 1..ev.slot_count() {
        if let Some(e) = ev.slot_refusal(s) {
            return Err(e.clone());
        }
        // A row whose bare `sh()` body would not be plain (spec §5a): any
        // lock does. `upgrade`'s ending is [`writer_policy`]'s.
        if bare_sh_slot(ev, s).is_some() {
            return Err(Error::BareShRow {
                slot: s,
                upgrade: false,
            });
        }
        if !ev.member_valid(0, s) {
            return Err(Error::Epoch0Invalid {
                slot: s,
                cause: epoch0_cause(ev, s),
            });
        }
        row_check(ev, s, &writer_epochs(ev, s))?;
    }
    if !is_classic(table) {
        duplicate_rows(ev)?;
    }
    Ok(())
}

/// The epochs the tip-free row check of slot s reads: 0 and E_s.
fn writer_epochs(ev: &Evaluator, s: usize) -> Vec<u64> {
    match ev.last_valid_epoch(s).unwrap_or(0) {
        0 => vec![0],
        last => vec![0, last],
    }
}

/// What `create` and `upgrade` write for rows 1 … S − 1 at a tip:
/// [`crate::rows::writer_table`] (structure, all-keep, `classic` with no lock,
/// no spending path, epoch 0, the row check at 0 and E_s, duplicates), then
/// per slot the first receivable epoch: a slot whose last valid epoch is
/// below it is refused ([`Error::SlotEndsBeforeReceivable`]), and the row
/// check runs there too. No override applies to any of these.
pub fn writer_policy(
    walk: &Walk,
    axis: EpochAxis,
    rows: Vec<Row>,
    ctx: &Ctx,
) -> Result<(SlotTable, u8), Error> {
    let (table, s_count) = crate::rows::writer_table(walk, axis, rows).map_err(|e| match e {
        Error::BareShRow { slot, .. } => Error::BareShRow {
            slot,
            upgrade: ctx.verb == Verb::Upgrade,
        },
        e => e,
    })?;
    let expanded = crate::rows::resolve(&table, s_count, &walk.units)?;
    let ev = Evaluator::from_walk(walk.clone(), axis, expanded)?;
    let first = ev
        .try_first_receivable_epoch(ctx.tip, ctx.lead)?
        .ok_or(Error::NoReceivableEpoch)?;
    writer_epoch_check(&ev, first)?;
    Ok((table, s_count))
}

/// Writer member checks at an already selected epoch. No epoch is invented here.
pub(crate) fn writer_epoch_check(ev: &Evaluator, first: u64) -> Result<(), Error> {
    for s in 0..ev.slot_count() {
        let last = ev.last_valid_epoch(s).ok_or(Error::Epoch0Invalid {
            slot: s,
            cause: String::new(),
        })?;
        if last < first {
            return Err(Error::SlotEndsBeforeReceivable {
                slot: s,
                last,
                first,
            });
        }
        row_check(ev, s, &[first])?;
    }
    Ok(())
}

/// Slot s's recovery finding (spec §4, §5a): why a recovery verb skips its
/// members, if it does: a row with no spending path, epoch 0 invalid, or a
/// member the row check refuses at epoch 0 or E_s, or whose written form
/// fails its assertion.
fn recovery_finding(ev: &Evaluator, s: usize) -> Option<Error> {
    if let Some(e) = bare_sh_slot(ev, s) {
        Some(e)
    } else if let Some(e) = ev.slot_refusal(s) {
        Some(e.clone())
    } else if !ev.member_valid(0, s) {
        Some(Error::Epoch0Invalid {
            slot: s,
            cause: epoch0_cause(ev, s),
        })
    } else {
        row_check(ev, s, &writer_epochs(ev, s)).err()
    }
}

/// What a recovery verb (`decode`, `verify`, `export`, `member --for-spend`)
/// prints for a card that breaks owner policy (spec §4: "reads a card that
/// breaks it and prints a warning with the consequence"): a row with no
/// spending path, a member the row check refuses at epoch 0 or E_s, a
/// duplicate row, a delta below the minimum. A written form that fails its
/// assertion is not owner policy but an implementation error (spec §5a,
/// review M-2 of the PR 39 build): [`written_form_notes`] names it.
pub fn policy_warnings(ev: &Evaluator, table: &SlotTable) -> Verdict {
    const NAMED: &str = ": owner policy, which `create` refuses; recovery derives every other \
                         member and names this one";
    const SKIPS: &str = ": owner policy, which `create` refuses; recovery skips this row's \
                         members that fail it and derives the rest";
    const SLOT_SKIPS: &str = ": owner policy, which `create` refuses; recovery skips every member \
                              of this slot and derives the rest";
    const DUPLICATE: &str = ": owner policy, which `create` refuses; recovery derives its members \
                             as any other's";
    let mut lines = Vec::new();
    // Slot 0 counts as a row for a bare `sh()` slot's own refusal (spec
    // §5a): a card from elsewhere whose template holds miniscript there.
    if let Some(e) = bare_sh_slot(ev, 0) {
        lines.push(format!("{e}{SLOT_SKIPS}"));
    } else if let Some(from) = row_check_skip(ev, 0) {
        // The template's own member (a malleable one, say), which `create`
        // refuses too.
        if let Some(e) = row_check_fails(ev, from, 0) {
            lines.push(format!("{e}{SLOT_SKIPS}"));
        }
    }
    for s in 1..ev.slot_count() {
        match recovery_finding(ev, s) {
            Some(e @ Error::BareShBody { .. }) => lines.push(format!("{e}{SLOT_SKIPS}")),
            None
            | Some(Error::WrittenFormInvalid { .. } | Error::WrittenFormInvalidSlot { .. }) => {}
            Some(
                e @ (Error::RowCheck { .. }
                | Error::RowCreatesMix { .. }
                | Error::RowScriptSize { .. }
                | Error::RowScriptSizeP2sh { .. }),
            ) => lines.push(format!("{e}{SKIPS}")),
            Some(e) => lines.push(format!("{e}{NAMED}")),
        }
    }
    if !is_classic(table) {
        if let Err(e) = duplicate_rows(ev) {
            lines.push(format!("{e}{DUPLICATE}"));
        }
    }
    for l in min_delta_lines(&ev.axis()) {
        lines.push(format!(
            "{l}: owner policy, which `create` refuses without `--small-delta`"
        ));
    }
    let outcome = if lines.is_empty() {
        Outcome::Pass
    } else {
        Outcome::Warn
    };
    Verdict::new(Guard::RecoveryPolicy, outcome, lines)
}

/// The lines a recovery verb (`decode`, `verify`, `export` and its
/// `--try-seatings`) prints on stderr, as they are, for each slot with a
/// written form that fails its assertion (spec §5a, spec PR 40 (3), spec PR
/// 41 (1)), per slot, in slot order: found by the check run once per slot,
/// "note: internal error (a bug): the written form of every valid member
/// of slot &lt;s&gt; fails its type or sanity check; please report it", every
/// member of the slot skipped; found by the row check of one member (at
/// epoch 0 or E_s), the per-member line naming its epoch, that member
/// skipped ([`written_form_member`]). `member` and `address` print none:
/// they exit 1 with the per-member line of the member asked for. Slot 0 is
/// the template as written, which no lowering touches.
pub fn written_form_notes(ev: &Evaluator) -> Vec<String> {
    (1..ev.slot_count())
        .filter_map(|s| written_form_note(ev, s))
        .collect()
}

/// Slot s's line of [`written_form_notes`], if it has one.
pub fn written_form_note(ev: &Evaluator, s: usize) -> Option<String> {
    if s == 0 {
        return None;
    }
    match recovery_finding(ev, s) {
        Some(e @ (Error::WrittenFormInvalid { .. } | Error::WrittenFormInvalidSlot { .. })) => {
            Some(format!("note: {e}"))
        }
        _ => None,
    }
}

/// Slot s's written-form failure of one member, found by the row check run
/// per member (at epoch 0 or E_s, at that epoch's values): its epoch and
/// recovery's note. A recovery verb skips that member only, with no
/// descriptor, and derives the others (spec §5a: `export` "skips that
/// member, which has no script it may write, and derives the others, and
/// the recovery verbs name it"; review m-3 of the spec PR 40 build, spec
/// PR 44 (2)); a failure found once per slot is the slot's
/// refusal ([`Evaluator::slot_refusal`]), which skips the whole slot.
pub fn written_form_member(ev: &Evaluator, s: usize) -> Option<(u64, String)> {
    if s == 0 {
        return None;
    }
    match recovery_finding(ev, s) {
        Some(e @ Error::WrittenFormInvalid { epoch, .. }) => Some((epoch, format!("note: {e}"))),
        _ => None,
    }
}

// ---- members the row check refuses in recovery (spec PR 44 (2)) ----------

/// Whether member (e, s)'s checked form fails the row check (spec §5a), a
/// row with no spending path aside (the slot's own refusal). An epoch with
/// no member tree does not fail.
fn row_check_fails(ev: &Evaluator, e: u64, s: usize) -> Option<Error> {
    // The slot's own refusal holds at every epoch, past E_s too.
    if let Some(err) = bare_sh_slot(ev, s) {
        return Some(err);
    }
    let m = ev.member(e, s).ok()?;
    let tree = m.checked_tree().ok()?;
    match check_member_tree(tree, s, e) {
        Ok(()) | Err(Error::NoSpendingPath { .. }) => None,
        Err(err) => Some(err),
    }
}

/// Whether member (e, s) is valid but has no spending path: a key-path-only
/// `tr()` whose internal key is unspendable, left when a row removes every
/// leaf (spec §5a: such a `tr()` "has no spending path"). A row with no
/// spending path in any other context is the slot's own refusal
/// ([`Evaluator::slot_refusal`]), whose members are not valid. Recovery
/// skips such a member as it skips a no-path row's (spec §7 `export`: "a
/// row with no spending path", spec PR 48 (10)): it holds nothing.
pub fn no_path_member(ev: &Evaluator, e: u64, s: usize) -> bool {
    if s == 0 || ev.slot_refusal(s).is_some() || !ev.member_valid(e, s) {
        return false;
    }
    let Ok(m) = ev.member(e, s) else {
        return false;
    };
    m.checked_tree().is_ok_and(|t| {
        matches!(
            check_member_tree(t, s, e),
            Err(Error::NoSpendingPath { .. })
        )
    })
}

/// The first epoch from which recovery skips slot s's members for the row
/// check (spec §5a *Rows must yield valid members*, §7 `export` *Members
/// the row check refuses*; spec PR 44 (2)), or `None` when it skips none.
/// The check runs at epoch 0 and E_s: a cause other than the script size
/// fails every member, so a failure at epoch 0 skips the slot from 0; the
/// size alone grows with the epoch (monotone), so a failure at E_s alone
/// skips from its threshold epoch, found by [`threshold_epoch`] (review
/// r170 N-3, r171 N-1). Slot 0, the template as written, is checked as any
/// other. A slot with its own refusal (a row with no
/// spending path, a written form failing once per slot) and a slot whose
/// epoch-0 member is invalid are not the row check's, but for a bare
/// `sh()` slot's own refusal (spec §5a), which skips every member of its
/// slot from epoch 0: `Some(0)`.
pub fn row_check_skip(ev: &Evaluator, s: usize) -> Option<u64> {
    // A bare `sh()` slot's own refusal (spec §5a): every member, from epoch
    // 0, slot 0 counting as a row, valid or not.
    if s < ev.slot_count() && bare_sh_slot(ev, s).is_some() {
        return Some(0);
    }
    if s >= ev.slot_count() || ev.slot_refusal(s).is_some() || !ev.member_valid(0, s) {
        return None;
    }
    if row_check_fails(ev, 0, s).is_some() {
        return Some(0);
    }
    let last = ev.last_valid_epoch(s).unwrap_or(0);
    if last > 0 && row_check_fails(ev, last, s).is_some() {
        return Some(threshold_epoch(0, last, |e| {
            row_check_fails(ev, e, s).is_some()
        }));
    }
    None
}

/// The row check's own text for member (e, s), without its "slot &lt;s&gt;,
/// epoch &lt;e&gt;: " (spec §7 `export`: "&lt;cause&gt; the row check's own text for
/// the first such member, without its 'slot &lt;s&gt;, epoch &lt;e&gt;: '"), or `None`
/// when the member passes it.
pub fn row_check_cause(ev: &Evaluator, e: u64, s: usize) -> Option<String> {
    let err = row_check_fails(ev, e, s)?.to_string();
    let head = format!("slot {s}, epoch {e}: ");
    // A slot's own refusal (a bare `sh()` body) names no epoch.
    let slot_head = format!("slot {s}: ");
    Some(
        err.strip_prefix(&head)
            .or_else(|| err.strip_prefix(&slot_head))
            .map_or(err.clone(), str::to_owned),
    )
}

/// The first epoch in `lo + 1 ..= hi` at which `fails` holds, given that it
/// does not at `lo`, does at `hi`, and is monotone between them (spec PR 44
/// (2): the size search). A binary search.
pub fn threshold_epoch(lo: u64, hi: u64, fails: impl Fn(u64) -> bool) -> u64 {
    // Invariant: !fails(lo) (or lo is below the range), fails(hi).
    let (mut lo, mut hi) = (lo, hi);
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if fails(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

/// Why md-codec writes no descriptor for a skipped member's script (spec §7
/// `export` *Members the row check refuses*: "&lt;reason&gt; one fixed phrase"),
/// or `None` when it writes one: a misplaced sorted fragment (§4's D rule),
/// a P2WSH script over the size limit, a bare `sh()` body over 520 bytes
/// (spec PR 48 (2), review r188 M-1), a script that is not well-typed.
pub fn no_descriptor_reason(tree: &Node) -> Option<&'static str> {
    if sorted_fragment_misplaced(tree) {
        return Some("a sortedmulti out of place, which md-codec does not write");
    }
    let a = member_analysis(tree);
    if let Some(kind) = a.size_kind {
        Some(match kind {
            ScriptSize::P2wsh => "its P2WSH script is over 3,600 bytes, which is not standard",
            ScriptSize::P2sh => "its P2SH script is over 520 bytes, the most a spend may push",
        })
    } else if a.type_error.is_some() {
        Some("it is not well-typed")
    } else {
        None
    }
}

// ---- epochs -----------------------------------------------------------------

/// Whether `upgrade`'s epoch-0 run adds epoch 0 to §6's open, reorder,
/// far-lock and lock-up window tests of slot `s`, the first receivable
/// epoch being `first` (spec §5: "every check that §5a and §6 run at the
/// first receivable epoch also runs at epoch 0, except §6's open, reorder,
/// far-lock and lock-up window tests on rows of slot 1 and up, which …
/// run from the first receivable epoch on, as in `create`, and not at
/// epoch 0 unless it is that epoch"; *default*, journeys r3, retiring r11
/// N3's epoch-0 run there). Slot 0 keeps it.
fn window_tests_at_zero(ctx: &Ctx, s: usize, first: u64) -> bool {
    ctx.verb == Verb::Upgrade && first > 0 && s == 0
}

/// The epochs a range test covers for slot s (spec §6: "from the first
/// receivable epoch to the row's last valid epoch E_s"; for `upgrade`
/// epoch 0 only as `window_tests_at_zero` says), ascending. The open test
/// of a marked row runs over these; the reorder and lock-up window sweeps
/// over [`swept_epochs`].
pub fn row_epochs(ev: &Evaluator, s: usize, ctx: &Ctx) -> Result<Vec<u64>, Error> {
    let (zero, first, last) = row_range(ev, s, ctx)?;
    Ok(epoch_list(zero, first, last))
}

/// The epochs the reorder and lock-up window sweeps of `create` and
/// `upgrade` cover for slot s: [`row_epochs`] to the row's last checked
/// epoch ([`last_checked_epoch`], spec §6 "How far `create` checks"). The
/// refusal of a range of more than [`MAX_GUARD_EPOCHS`] epochs looks at
/// E_s, not the cap (spec §6: "the writer's refusal of a range of more than
/// 100,000 epochs, which looks at E_s, not the cap").
pub fn swept_epochs(ev: &Evaluator, s: usize, ctx: &Ctx) -> Result<Vec<u64>, Error> {
    let (zero, first, last) = row_range(ev, s, ctx)?;
    let last = match sweep_cap(ev, ctx)? {
        Some(cap) => last.min(cap),
        None => last,
    };
    Ok(epoch_list(zero, first, last))
}

/// Slot s's range for the range tests: whether epoch 0 is added, the first
/// receivable epoch and E_s, refused above [`MAX_GUARD_EPOCHS`] epochs.
fn row_range(ev: &Evaluator, s: usize, ctx: &Ctx) -> Result<(bool, u64, u64), Error> {
    let first = ev
        .try_first_receivable_epoch(ctx.tip, ctx.lead)?
        .ok_or(Error::NoReceivableEpoch)?;
    let last = ev.last_valid_epoch(s).ok_or_else(|| Error::Epoch0Invalid {
        slot: s,
        cause: epoch0_cause(ev, s),
    })?;
    if last < first {
        return Err(Error::SlotEndsBeforeReceivable {
            slot: s,
            last,
            first,
        });
    }
    let zero = window_tests_at_zero(ctx, s, first);
    let count = (last - first + 1).saturating_add(u64::from(zero));
    if count > MAX_GUARD_EPOCHS {
        return Err(Error::GuardRangeTooLarge {
            slot: s,
            epochs: count,
        });
    }
    Ok((zero, first, last))
}

/// Epoch 0 when `zero`, then `first ..= last`.
fn epoch_list(zero: bool, first: u64, last: u64) -> Vec<u64> {
    let mut out = Vec::with_capacity((last - first + 1) as usize + usize::from(zero));
    if zero {
        out.push(0);
    }
    out.extend(first..=last);
    out
}

// ---- how far `create` checks (spec §6) ---------------------------------------

/// The cap of the reorder and lock-up window sweeps (spec §6 "How far
/// `create` checks"): max(e_f, e₂), e₂ being [`e_hi`] at the run's tip with
/// twice the card's horizon (both kinds on a card with two, as `export`
/// computes e_hi); `None` with `--check-all-epochs`, every row then swept to
/// its E_s.
pub fn sweep_cap(ev: &Evaluator, ctx: &Ctx) -> Result<Option<u64>, Error> {
    if ctx.check_all_epochs {
        return Ok(None);
    }
    let first = ev
        .try_first_receivable_epoch(ctx.tip, ctx.lead)?
        .ok_or(Error::NoReceivableEpoch)?;
    let e2 = e_hi(ev, ctx.tip, ctx.horizon_years.saturating_mul(2));
    Ok(Some(first.max(e2)))
}

/// Slot s's last checked epoch: min(E_s, max(e_f, e₂)) ([`sweep_cap`]), its
/// E_s with `--check-all-epochs`; `None` for a slot with no valid epoch.
pub fn last_checked_epoch(ev: &Evaluator, s: usize, ctx: &Ctx) -> Result<Option<u64>, Error> {
    let Some(last) = ev.last_valid_epoch(s) else {
        return Ok(None);
    };
    Ok(Some(match sweep_cap(ev, ctx)? {
        Some(cap) => last.min(cap),
        None => last,
    }))
}

/// Whether the cap stops slot s before its E_s (spec §6 "How far `create`
/// checks"; the kit notes' ", checked to epoch \<c\>" suffix): only rows 1 and
/// up, whose reorder and lock-up window tests sweep.
pub fn capped_row(ev: &Evaluator, s: usize, ctx: &Ctx) -> Result<Option<u64>, Error> {
    if s == 0 || ev.slot_refusal(s).is_some() {
        return Ok(None);
    }
    let (Some(last), Some(c)) = (ev.last_valid_epoch(s), last_checked_epoch(ev, s, ctx)?) else {
        return Ok(None);
    };
    Ok((c < last).then_some(c))
}

/// The line `create` and `upgrade` print when the cap stops some row before
/// its E_s (spec §6 "How far `create` checks"): "the reorder and lock-up
/// window tests checked each row to epoch \<c\> (slot 0's earliest deadline
/// there about \<date\>); …", \<c\> the largest last checked epoch, \<date\> slot
/// 0's earliest in-range deadline at epoch \<c\>, dated from the tip as §6
/// dates heights (9 minutes per block). `None` when the cap stops no row
/// (and with `--check-all-epochs`).
pub fn checked_line(ev: &Evaluator, ctx: &Ctx) -> Result<Option<String>, Error> {
    let mut stopped = false;
    let mut c: Option<u64> = None;
    for s in 1..ev.slot_count() {
        if ev.slot_refusal(s).is_some() {
            continue;
        }
        if let Some(l) = last_checked_epoch(ev, s, ctx)? {
            c = Some(c.map_or(l, |x| x.max(l)));
        }
        stopped |= capped_row(ev, s, ctx)?.is_some();
    }
    let (true, Some(c)) = (stopped, c) else {
        return Ok(None);
    };
    let date = earliest_deadline_date(ev, c, ctx.tip)
        .map(|d| format!(" (slot 0's earliest deadline there {d})"))
        .unwrap_or_default();
    Ok(Some(format!(
        "the reorder and lock-up window tests checked each row to epoch {c}{date}; a later \
         epoch is checked when `member` or `address` hands it out; `--check-all-epochs` checks \
         every epoch to each row's last"
    )))
}

/// The warning `--check-all-epochs` prints when the cap stops no row (spec
/// §6 "How far `create` checks": "`--check-all-epochs` changes nothing
/// here"); `None` without the flag or when the cap stops some row.
pub fn check_all_noop_warning(ev: &Evaluator, ctx: &Ctx) -> Result<Option<String>, Error> {
    if !ctx.check_all_epochs {
        return Ok(None);
    }
    let capped = Ctx {
        check_all_epochs: false,
        ..*ctx
    };
    Ok(checked_line(ev, &capped)?
        .is_none()
        .then(|| CHECK_ALL_NOOP.to_owned()))
}

/// The text of [`check_all_noop_warning`].
pub const CHECK_ALL_NOOP: &str = "`--check-all-epochs` changes nothing here";

/// Slot 0's earliest in-range deadline at epoch e as a date: each kind's
/// D_k(e) within its `after()` range, the earlier by a height dated from the
/// tip at 9 minutes per block (spec §6 "Dates are estimates"). The text
/// after "there": "about \<date\>", or, for a height above the tip, "at block
/// \<H\>, estimated between \<e\> and \<l\>" (the date band).
fn earliest_deadline_date(ev: &Evaluator, e: u64, tip: Tip) -> Option<String> {
    [AbsKind::Height, AbsKind::Time]
        .into_iter()
        .filter_map(|k| {
            let d = ev.deadline(k, e)?;
            k.in_range(d).then(|| match k {
                AbsKind::Height => (tip::height_time_i128(i128::from(d), tip), Some(d)),
                AbsKind::Time => (i128::from(d), None),
            })
        })
        .min()
        .map(|(t, height)| match height {
            Some(h) if h > tip.height => format!(
                "at block {}, {}",
                tip::fmt_int(i128::from(h)),
                tip::band_text(i128::from(h), tip)
            ),
            _ => format!("about {}", tip::format_date_i128(t)),
        })
}

/// The epochs a single-epoch check covers (spec §5: for `upgrade`, "every
/// check that §5a and §6 run at the first receivable epoch also runs at
/// epoch 0"), except §6's window tests ([`window_first_epochs`]).
pub fn first_epochs(ev: &Evaluator, ctx: &Ctx) -> Result<Vec<u64>, Error> {
    let first = ev
        .try_first_receivable_epoch(ctx.tip, ctx.lead)?
        .ok_or(Error::NoReceivableEpoch)?;
    Ok(if ctx.verb == Verb::Upgrade && first > 0 {
        vec![0, first]
    } else {
        vec![first]
    })
}

/// The epochs §6's single-epoch window tests (the open test of an
/// unmarked row, the far-lock test) cover for slot s: the first receivable
/// epoch, and epoch 0 only as `window_tests_at_zero` says (spec §5).
/// The other checks run over [`first_epochs`].
pub fn window_first_epochs(ev: &Evaluator, s: usize, ctx: &Ctx) -> Result<Vec<u64>, Error> {
    let first = ev
        .try_first_receivable_epoch(ctx.tip, ctx.lead)?
        .ok_or(Error::NoReceivableEpoch)?;
    Ok(if window_tests_at_zero(ctx, s, first) {
        vec![0, first]
    } else {
        vec![first]
    })
}

/// Why slot `s`'s member at epoch 0 is invalid, as the tail of
/// [`Error::Epoch0Invalid`]: the first out-of-range lock, its value and the
/// bound it breaks (errata E53 M-y); empty when no lock explains it.
pub fn epoch0_cause(ev: &Evaluator, s: usize) -> String {
    let Ok(m) = ev.member(0, s) else {
        return String::new();
    };
    let Some(l) = m.locks.iter().find(|l| !l.in_range) else {
        return String::new();
    };
    let v = tip::fmt_int(i128::from(l.value));
    match l.kind {
        AbsKind::Time if l.value > 2_147_483_647 => format!(
            ": its `after({v})` is a time above 2,147,483,647 (2³¹ − 1), the largest `after()` time"
        ),
        AbsKind::Time => {
            format!(": its `after({v})` is a time below 500,000,000, the smallest `after()` time")
        }
        AbsKind::Height if l.value >= 500_000_000 => format!(
            ": its `after({v})` is a height of 500,000,000 or above, which would read as a time; the largest `after()` height is 499,999,999"
        ),
        AbsKind::Height => format!(": its `after({v})` is a height below 1"),
    }
}

/// Epochs as text: `0-3, 7`.
pub fn epochs_text(epochs: &[u64]) -> String {
    let mut v: Vec<u64> = epochs.to_vec();
    v.sort_unstable();
    v.dedup();
    let mut parts = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j + 1 < v.len() && v[j + 1] == v[j] + 1 {
            j += 1;
        }
        parts.push(if j == i {
            v[i].to_string()
        } else {
            format!("{}-{}", v[i], v[j])
        });
        i = j + 1;
    }
    parts.join(", ")
}

/// Epochs as a noun phrase: `epoch 3` for one, `epochs 0-3, 7` for more
/// (errata E53 batch N3, journeys J1 N12, J4 N3, J5 N-1).
pub fn epochs_label(epochs: &[u64]) -> String {
    let mut v: Vec<u64> = epochs.to_vec();
    v.sort_unstable();
    v.dedup();
    format!(
        "{} {}",
        if v.len() == 1 { "epoch" } else { "epochs" },
        epochs_text(epochs)
    )
}

/// Seats as a noun phrase: `seat @0` for one, `seats @0, @1` for more
/// (errata E53 batch N3).
pub fn seats_text(seats: &[String]) -> String {
    format!(
        "{} {}",
        if seats.len() == 1 { "seat" } else { "seats" },
        seats.join(", ")
    )
}

// ---- the open test ----------------------------------------------------------

/// A path the open test finds open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPath {
    /// The path's keys.
    pub keys: BTreeSet<u8>,
    /// The epoch.
    pub epoch: u64,
    /// At the first open deposit, it opens within the short-delay threshold
    /// of the deposit while slot 0's does not.
    pub short: bool,
    /// At the first open deposit, it opens earlier than slot 0's by more
    /// than the threshold.
    pub earlier: bool,
    /// The axis it was decided on.
    pub axis: Axis,
    /// The first and last deposits (on the axis) at which it is open (the
    /// infimum and supremum: an end where it opens strictly after a
    /// breakpoint is that breakpoint).
    pub deposits: (i128, i128),
    /// The member path's opening (on the axis) for the first such deposit.
    pub opens: i128,
}

/// The open test of member (e, s) for a deposit at the tip (spec §6 "Short
/// locks are never handed out by accident").
pub fn open_at_tip(ev: &Evaluator, e: u64, s: usize, tip: Tip) -> Result<Vec<OpenPath>, Error> {
    open_test(ev, e, s, tip, Deposits::AtTip)
}

/// The open test of member (e, s) over every deposit of its hand-out range
/// (the reorder test's), decided exactly (spec §6: "Its decision over the
/// range is the reorder test's exact decision").
pub fn open_over_range(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    lead: Lead,
) -> Result<Vec<OpenPath>, Error> {
    open_test(ev, e, s, tip, Deposits::Range(lead))
}

/// The open test at `create` and `upgrade` (spec §6): every row's verdict is
/// printed; an unmarked row is tested at the first receivable epoch (for
/// `upgrade` not at epoch 0 on a row of slot 1 and up unless it is that
/// epoch, §5) for a deposit at the tip and never refused there;
/// a marked row is tested over its whole receivable range and refused when
/// open (`--open-slot`, which sets its open-consent bit).
pub fn open_verdict(ev: &Evaluator, s: usize, ctx: &Ctx, mark: OwnMark) -> Result<Verdict, Error> {
    match mark {
        OwnMark::Unmarked => {
            let mut found = Vec::new();
            for e in window_first_epochs(ev, s, ctx)? {
                found.extend(open_at_tip(ev, e, s, ctx.tip)?);
            }
            if found.is_empty() {
                return Ok(Verdict::new(
                    Guard::Open,
                    Outcome::Pass,
                    vec![format!("slot {s}: not open")],
                ));
            }
            let epochs: Vec<u64> = found.iter().map(|o| o.epoch).collect();
            let mut lines = vec![format!(
                "slot {s}: open at {} for a deposit at the tip (not refused here; `member` \
                 and `address` refuse it without `--open-slot`)",
                epochs_label(&epochs)
            )];
            lines.extend(open_lines(&found, ctx.tip));
            Ok(Verdict::new(Guard::Open, Outcome::Pass, lines))
        }
        OwnMark::Marked { .. } => {
            let epochs = row_epochs(ev, s, ctx)?;
            let mut found = Vec::new();
            par::try_for_each_ordered(
                &epochs,
                |&e| open_over_range(ev, e, s, ctx.tip, ctx.lead),
                |o| {
                    found.extend(o);
                    ControlFlow::Continue(())
                },
            )?;
            if found.is_empty() {
                return Ok(Verdict::new(
                    Guard::Open,
                    Outcome::Pass,
                    vec![format!(
                        "slot {s} (own wallet): not open at any receivable epoch"
                    )],
                ));
            }
            let mut lines = vec![format!("slot {s} (own wallet): open")];
            lines.extend(open_lines(&found, ctx.tip));
            let mut v = Verdict::new(Guard::Open, Outcome::Refuse, lines);
            v.on_override = vec![format!("sets row {s}'s open-consent bit")];
            Ok(v)
        }
    }
}

/// The open test at hand-out (`member`, `address`; spec §6): skipped for a
/// marked row whose open-consent bit is set, which still prints each path
/// that opens within the threshold or earlier than slot 0's; otherwise
/// refused when open (`--open-slot`).
pub fn open_handout(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    mark: OwnMark,
) -> Result<Verdict, Error> {
    let found = open_at_tip(ev, e, s, tip)?;
    if mark == (OwnMark::Marked { open_consent: true }) {
        let early = early_lines(ev, e, s, tip)?;
        if early.is_empty() {
            return Ok(Verdict::new(Guard::Open, Outcome::Pass, Vec::new()));
        }
        let mut lines = vec![if found.is_empty() {
            format!(
                "slot {s} (own wallet, open consented): epoch {e} is not open, but a path opens \
                 earlier than at slot 0"
            )
        } else {
            format!("slot {s} (own wallet, open consented): epoch {e} is open")
        }];
        lines.extend(early);
        return Ok(Verdict::new(Guard::Open, Outcome::Warn, lines));
    }
    if found.is_empty() {
        return Ok(Verdict::new(Guard::Open, Outcome::Pass, Vec::new()));
    }
    let mut lines = vec![format!("slot {s}, epoch {e}: open")];
    lines.extend(open_lines(&found, tip));
    Ok(Verdict::new(Guard::Open, Outcome::Refuse, lines))
}

/// `--accept-clamped` (spec §6): a member with a lock clamped at its minimum
/// by a shift, to-deadline or add-deadline (not by `open`) is refused unless
/// given the flag, which prints "spendable immediately by" and the keys of
/// each such path.
pub fn clamped_verdict(ev: &Evaluator, e: u64, s: usize) -> Result<Verdict, Error> {
    let mut lines = Vec::new();
    let mut spend = Vec::new();
    for (p, q) in ev.member_key_sets(e, s)? {
        let clamped = p.locks.iter().any(|l| {
            l.clamped && matches!(l.origin, LockOrigin::Shift(_) | LockOrigin::Deadline(_))
        });
        if clamped {
            let keys = q.path_text(&p);
            lines.push(format!(
                "slot {s}, epoch {e}: the {keys} path has a lock clamped at its minimum"
            ));
            spend.push(format!("spendable immediately by {keys}"));
        }
    }
    if lines.is_empty() {
        return Ok(Verdict::new(Guard::Clamped, Outcome::Pass, lines));
    }
    let mut v = Verdict::new(Guard::Clamped, Outcome::Refuse, lines);
    v.on_override = spend;
    Ok(v)
}

/// The decode/verify warning for consent bits (spec §3): for each marked row
/// whose open-consent bit is set, the open test with the exact decision at
/// every epoch 0 … E_s over each epoch's whole window (every deposit from
/// height 0 or time 0 on, no upper end); a row found open nowhere warns. It
/// takes no tip.
pub fn unneeded_consent_warning(ev: &Evaluator, marks: &[OwnMark]) -> Result<Verdict, Error> {
    let mut lines = Vec::new();
    for (i, mark) in marks.iter().enumerate() {
        let s = i + 1;
        if *mark != (OwnMark::Marked { open_consent: true }) || ev.slot_refusal(s).is_some() {
            continue;
        }
        let Some(last) = ev.last_valid_epoch(s) else {
            continue;
        };
        if last >= MAX_GUARD_EPOCHS {
            lines.push(format!(
                "consent bit set on row {s}: not checked, its {} epochs exceed this release's \
                 bound of {} for the open test",
                tip::fmt_int(i128::from(last) + 1),
                tip::fmt_int(i128::from(MAX_GUARD_EPOCHS))
            ));
            continue;
        }
        if open_somewhere(ev, s)? == Some(false) {
            lines.push(format!(
                "consent bit set on row {s}, which this release finds never open: harmless, but \
                 no release of this version writes it when it agrees; check this is the card \
                 you engraved"
            ));
        }
    }
    let outcome = if lines.is_empty() {
        Outcome::Pass
    } else {
        Outcome::Warn
    };
    Ok(Verdict::new(Guard::UnneededConsent, outcome, lines))
}

/// Whether slot s is open anywhere (spec §7 `decode`: "whether it is open or
/// a lock-up (§6)"): the open test with the exact decision at every epoch 0
/// … E_s over each epoch's whole window, as [`unneeded_consent_warning`]
/// runs it, with no tip. `None` for a slot with no valid epoch, a refused
/// slot, or one whose epochs exceed this release's bound for the open test.
///
/// The answer is a pure function of the evaluator and s, so it is computed
/// once per slot and kept (`Err` included) for the evaluator and its clones
/// (phase GS, `design/PLAN_mr_guard_sweep_speed.md` D2). Only such pure
/// results may be kept: a future outcome that depends on context (a cancel
/// flag, progress, a tip) must bypass the memo.
pub fn open_somewhere(ev: &Evaluator, s: usize) -> Result<Option<bool>, Error> {
    match ev.caches().open.get(s) {
        Some(cell) => cell.get_or_init(|| open_somewhere_uncached(ev, s)).clone(),
        None => open_somewhere_uncached(ev, s),
    }
}

/// [`open_somewhere`], computed.
fn open_somewhere_uncached(ev: &Evaluator, s: usize) -> Result<Option<bool>, Error> {
    if ev.slot_refusal(s).is_some() {
        return Ok(None);
    }
    let Some(last) = ev.last_valid_epoch(s) else {
        return Ok(None);
    };
    if last >= MAX_GUARD_EPOCHS {
        return Ok(None);
    }
    ev.caches()
        .open_sweeps
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let epochs: Vec<u64> = (0..=last).collect();
    let mut open = false;
    par::try_for_each_ordered(
        &epochs,
        |&e| open_test(ev, e, s, GENESIS, Deposits::Window).map(|o| !o.is_empty()),
        |o| {
            if o {
                open = true;
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        },
    )?;
    Ok(Some(open))
}

// ---- the reorder test -------------------------------------------------------

/// An inversion the reorder test finds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inversion {
    /// The keys of the path that opens first at slot 0 (P).
    pub first: BTreeSet<u8>,
    /// The keys of the path that opens before it at the member (Q), or, for
    /// a removal, of the removed paths.
    pub second: BTreeSet<u8>,
    /// A row that removes every path opening before P at slot 0 while P
    /// survives.
    pub removal: bool,
    /// The epochs where it holds.
    pub epochs: Vec<u64>,
    /// The axis.
    pub axis: Axis,
    /// The smallest and largest deposit-to-deadline gap where it holds, on
    /// the axis (none on a card with no deadline).
    pub gaps: Option<(i128, i128)>,
    /// Whether it holds for a deposit at the tip.
    pub at_tip: bool,
    /// The first and last deposits (on the axis) where it holds (infimum
    /// and supremum).
    pub deposits: (i128, i128),
}

/// The reorder test of member (e, s) over its hand-out range (spec §6 "Rows
/// keep the order of paths unless told otherwise").
pub fn reorder_at(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    lead: Lead,
) -> Result<Vec<Inversion>, Error> {
    let mp = ev.member_paths(e, s)?;
    let sp = ev.reference_paths(e)?;
    let corr = correspond(&mp, &sp)?;
    let gone = removed(&mp, &sp);
    let mut out: Vec<Inversion> = Vec::new();
    let push = |inv: Inversion, out: &mut Vec<Inversion>| {
        if !out
            .iter()
            .any(|x| (&x.first, &x.second, x.removal) == (&inv.first, &inv.second, inv.removal))
        {
            out.push(inv);
        }
    };
    // A surviving path Q that opens before P, which opened first at slot 0.
    // Whether each path opens as it does at slot 0, once per path rather
    // than once per pair (errata E53 Minors review r1, M6: a 16-unit table
    // checked this for every pair at every epoch).
    let unchanged: Vec<bool> = corr.iter().map(|(pm, p0)| pm.same_opening(p0)).collect();
    type PathPieces = Option<(Vec<Piece>, Vec<Piece>)>;
    let mut cache: [Vec<PathPieces>; 2] = [vec![None; corr.len()], vec![None; corr.len()]];
    let mut ranges: [Option<(i128, i128)>; 2] = [None, None];
    for (i, (pm, p0)) in corr.iter().enumerate() {
        for (j, (qm, q0)) in corr.iter().enumerate() {
            if i == j || std::ptr::eq(*p0, *q0) {
                continue;
            }
            if unchanged[i] && unchanged[j] {
                continue;
            }
            let axis = axis_of(
                p0.locks
                    .iter()
                    .chain(&q0.locks)
                    .chain(&pm.locks)
                    .chain(&qm.locks),
            );
            // Slot 0's order at the nominal 600 s; the member's at a common
            // rate ρ, inverted when Q opens before P for some ρ (errata E28),
            // decided by the region rule ([`q_before_p`]).
            // A path's pieces and the hand-out range depend only on the
            // axis, so each is built once per axis, not once per pair (errata
            // E53 Minors review r1, M6).
            let ax = usize::from(axis == Axis::Time);
            for &k in &[i, j] {
                if cache[ax][k].is_none() {
                    let (km, k0) = &corr[k];
                    cache[ax][k] =
                        Some((pieces(&k0.locks, axis, tip), pieces(&km.locks, axis, tip)));
                }
            }
            let (pp0, ppm) = cache[ax][i].as_ref().expect("cached above");
            let (qp0, qpm) = cache[ax][j].as_ref().expect("cached above");
            let regions = reorder_regions(pp0, qp0, ppm, qpm)?;
            let (lo, hi) =
                *ranges[ax].get_or_insert_with(|| handout_range(&mp, &sp, axis, tip, lead));
            if let Some((a, b)) = span_any(&regions, lo, hi)? {
                let dep = (a.floor(), b.ceil());
                let at_tip = span_any(&regions, lo, lo)?.is_some();
                push(
                    Inversion {
                        first: p0.keys.clone(),
                        second: qm.keys.clone(),
                        removal: false,
                        epochs: vec![e],
                        axis,
                        gaps: gaps(ev, e, axis, tip, dep),
                        at_tip,
                        deposits: dep,
                    },
                    &mut out,
                );
            }
        }
    }
    // A row that removes every path opening before P while P survives.
    if !gone.is_empty() {
        for (pm, p0) in &corr {
            let axis = axis_of(sp.iter().flat_map(|p| &p.locks).chain(&pm.locks));
            let others: Vec<&Path> = sp.iter().filter(|x| !std::ptr::eq(*x, *p0)).collect();
            let p0o = opening(&p0.locks, axis, Rate::Nominal, tip);
            let oo: Vec<Opening> = others
                .iter()
                .map(|x| opening(&x.locks, axis, Rate::Nominal, tip))
                .collect();
            let mut all: Vec<&Opening> = oo.iter().collect();
            all.push(&p0o);
            let (lo, hi) = handout_range(&mp, &sp, axis, tip, lead);
            let pts = decision_points(&all, &[], lo, Some(hi));
            let mut second = BTreeSet::new();
            let holds: Vec<bool> = pts
                .iter()
                .map(|&t2| {
                    let before: Vec<&Path> = others
                        .iter()
                        .zip(&oo)
                        .filter(|(_, o)| o.at2(t2) < p0o.at2(t2))
                        .map(|(x, _)| *x)
                        .collect();
                    let h = !before.is_empty()
                        && before
                            .iter()
                            .all(|x| gone.iter().any(|g| std::ptr::eq(*g, *x)));
                    if h {
                        for x in &before {
                            second.extend(x.keys.iter().copied());
                        }
                    }
                    h
                })
                .collect();
            if let Some(dep) = extent(&pts, &holds, false) {
                push(
                    Inversion {
                        first: p0.keys.clone(),
                        second,
                        removal: true,
                        epochs: vec![e],
                        axis,
                        gaps: gaps(ev, e, axis, tip, dep),
                        at_tip: holds[0],
                        deposits: dep,
                    },
                    &mut out,
                );
            }
        }
    }
    Ok(out)
}

/// The reorder test at `create` and `upgrade` over the row's swept epochs
/// ([`swept_epochs`]): refused unless `--reorder-slot`, or the row is marked
/// (the mark is the consent, and the inversions only print).
pub fn reorder_verdict(
    ev: &Evaluator,
    s: usize,
    ctx: &Ctx,
    marked: bool,
) -> Result<Verdict, Error> {
    Ok(reorder_row(ev, s, ctx, marked)?.0)
}

/// The epochs at which [`reorder_verdict`] finds an inversion, ascending (the
/// kit notes' "at epochs \<ranges\> the order of paths changes", spec §7
/// `create`).
pub fn reorder_epochs(ev: &Evaluator, s: usize, ctx: &Ctx) -> Result<Vec<u64>, Error> {
    Ok(reorder_row(ev, s, ctx, false)?.1)
}

/// [`reorder_verdict`] and its epochs, memoized on the evaluator.
fn reorder_row(
    ev: &Evaluator,
    s: usize,
    ctx: &Ctx,
    marked: bool,
) -> Result<(Verdict, Vec<u64>), Error> {
    let key = (
        s,
        marked,
        ctx.verb == Verb::Upgrade,
        ctx.tip.height,
        ctx.tip.time,
        ctx.lead.blocks,
        ctx.lead.seconds,
        ctx.horizon_years,
        ctx.check_all_epochs,
    );
    if let Some(v) = ev
        .reorder_memo()
        .lock()
        .ok()
        .and_then(|m| m.get(&key).cloned())
    {
        return Ok(v);
    }
    let v = reorder_verdict_uncached(ev, s, ctx, marked)?;
    if let Ok(mut m) = ev.reorder_memo().lock() {
        m.insert(key, v.clone());
    }
    Ok(v)
}

fn reorder_verdict_uncached(
    ev: &Evaluator,
    s: usize,
    ctx: &Ctx,
    marked: bool,
) -> Result<(Verdict, Vec<u64>), Error> {
    let epochs = swept_epochs(ev, s, ctx)?;
    let mut all = Vec::new();
    par::try_for_each_ordered(
        &epochs,
        |&e| reorder_at(ev, e, s, ctx.tip, ctx.lead),
        |r| {
            all.extend(r);
            ControlFlow::Continue(())
        },
    )?;
    if all.is_empty() {
        return Ok((
            Verdict::new(Guard::Reorder, Outcome::Pass, Vec::new()),
            Vec::new(),
        ));
    }
    let mut found: Vec<u64> = all.iter().flat_map(|i| i.epochs.iter().copied()).collect();
    found.sort_unstable();
    found.dedup();
    let mut lines = vec![format!("slot {s}: the order of paths changes")];
    if marked {
        lines.push(format!(
            "slot {s} is its own wallet: the mark consents to the new order, so this only warns"
        ));
    }
    // The epochs listed are those the cap let the test reach (errata E55
    // nits; journey J5 N4).
    let cap = capped_row(ev, s, ctx)?;
    lines.extend(inversion_lines(&all).into_iter().map(|l| match cap {
        Some(c) => format!("{l} (checked to epoch {c})"),
        None => l,
    }));
    let outcome = if marked {
        Outcome::Warn
    } else {
        Outcome::Refuse
    };
    Ok((Verdict::new(Guard::Reorder, outcome, lines), found))
}

/// The reorder re-test at hand-out (spec §6): an unmarked row is refused on
/// an inversion at any deposit of the range, at the tip or later, unless
/// `--reorder-slot` (owner, 2026-10-04 22:41 UTC, "Refuse at hand-out"). When
/// the order holds at the tip but inverts for a later deposit, the refusal
/// adds "the order of paths inverts for a deposit after \<date\>: give
/// `--reorder-slot` to hand it out", and the flag prints "deposit before
/// \<date\> or the order inverts"; an inversion already at the tip prints
/// first, under the flag, "the order of paths is already inverted for a
/// deposit now: the \<keys\> path opens before the \<keys\> path"
/// (*default*, r116 I-3). A marked row only warns, as before: when the order
/// holds at the tip, with "deposit before \<date\> or the order inverts".
pub fn reorder_handout(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    lead: Lead,
    marked: bool,
) -> Result<Verdict, Error> {
    let inv = reorder_at(ev, e, s, tip, lead)?;
    if inv.is_empty() {
        return Ok(Verdict::new(Guard::Reorder, Outcome::Pass, Vec::new()));
    }
    let mut lines = vec![format!("slot {s}, epoch {e}: the order of paths changes")];
    if marked {
        lines.push(format!(
            "slot {s} is its own wallet: the mark consents to the new order, so this only warns"
        ));
    }
    lines.extend(inversion_lines(&inv));
    let now = inv.iter().any(|i| i.at_tip);
    let earliest = inv.iter().min_by_key(|i| i.deposits.0);
    // The refusal's date stays one date (it is no site of the date band,
    // spec §11.2 *The date band, site by site*); "deposit before" is site 5.
    let first = earliest
        .map(|i| axis_date(i.axis, i.deposits.0, tip))
        .unwrap_or_default();
    let before_at = earliest
        .map(|i| axis_before(i.axis, i.deposits.0, tip))
        .unwrap_or_default();
    let before = format!("deposit before {before_at} or the order inverts");
    if marked {
        if !now {
            lines.push(before);
        }
        return Ok(Verdict::new(Guard::Reorder, Outcome::Warn, lines));
    }
    let mut v = Verdict::new(Guard::Reorder, Outcome::Refuse, lines);
    if now {
        v.override_first = inv.iter().filter(|i| i.at_tip).map(at_tip_line).collect();
    } else {
        v.refusal_only = vec![format!(
            "the order of paths inverts for a deposit after {first}: give `--reorder-slot` to \
             hand it out"
        )];
        v.on_override = vec![before];
    }
    Ok(v)
}

/// The hand-out's line for an inversion that holds for a deposit at the tip,
/// printed first under `--reorder-slot` (spec §6, *default*, r116 I-3): "the
/// order of paths is already inverted for a deposit now: the \<keys\> path
/// opens before the \<keys\> path", the path that now opens first named
/// first (for a removal, the surviving path, before the removed ones).
fn at_tip_line(i: &Inversion) -> String {
    let (a, b) = if i.removal {
        (&i.first, &i.second)
    } else {
        (&i.second, &i.first)
    };
    format!(
        "the order of paths is already inverted for a deposit now: the {} path opens before \
         the {} path",
        keys_text(a),
        keys_text(b)
    )
}

// ---- lock-up ----------------------------------------------------------------

/// Whether slot s is a lock-up (spec §6: "A row that leaves no path
/// spendable without a lock when slot 0 has one").
pub fn is_lockup(ev: &Evaluator, s: usize) -> Result<bool, Error> {
    let slot0 = ev.shape_paths(0)?;
    let member = ev.shape_paths(s)?;
    Ok(slot0.iter().any(Path::is_lockless) && !member.iter().any(Path::is_lockless))
}

/// Each path's opening at epoch e for a deposit at the tip, one line per
/// path, with its quorum: `the 2 of @0, @1, @2 path opens at …` (the lock-up and
/// far-lock prints; dates at 9 minutes per block), a path with a relative
/// lock adding "for a deposit at the tip: each UTXO's confirmation + N
/// blocks".
pub fn opening_lines(ev: &Evaluator, e: u64, s: usize, tip: Tip) -> Result<Vec<String>, Error> {
    Ok(ev
        .member_key_sets(e, s)?
        .iter()
        .map(|(p, q)| path_opening(p, &q.path_text(p), tip).0)
        .collect())
}

/// One path's opening line ([`opening_lines`]) and its **earliest estimated
/// opening** in unix seconds (spec §6 *Late unlocks are refused*: the first
/// date of the line, the band's early edge for a height above the tip, the
/// date of a time), `None` for a path with no lock or whose locks the tip
/// has reached. `keys` names the path's keys.
fn path_opening(p: &Path, keys: &str, tip: Tip) -> (String, Option<i128>) {
    let axis = axis_of(&p.locks);
    let at = opening(&p.locks, axis, Rate::Fast, tip).at(tip_on(axis, tip));
    // A relative lock opens at each deposit's confirmation plus its wait:
    // the value above is a deposit at the tip's (errata E51 "fix-list Minors
    // and Nits", journey J2 F5).
    let rel = relative_wait(&p.locks);
    let per = if rel.is_empty() {
        String::new()
    } else {
        format!(" for a deposit at the tip: {rel}")
    };
    if axis == Axis::Height && at > i128::from(tip.height) {
        // Form P (the date band): the path's opening, a height above the
        // tip.
        let line = format!(
            "the {keys} path is {} (block {}){per}",
            tip::band_phrase("estimated to open", at, tip),
            tip::fmt_int(at)
        );
        let early = i128::from(tip.time)
            + (at - i128::from(tip.height)) * tip::BAND_EARLY_SECONDS_PER_BLOCK;
        return (line, Some(early));
    }
    let line = format!(
        "the {keys} path opens at {}{per}",
        axis_value(axis, at, tip)
    );
    let earliest = (axis == Axis::Time && at > i128::from(tip.time)).then_some(at);
    (line, earliest)
}

// ---- late unlocks (W-14 stage 2; owner ruling 2026-10-29, errata E62 item 12) ----

/// 2046-01-01 00:00 UTC in unix seconds: a path whose earliest estimated
/// opening is on or after it is refused unless `--accept-late-unlock` (spec
/// §6 *Late unlocks are refused*).
pub const LATE_UNLOCK_UNIX: i128 = 2_398_377_600;

/// 2141-01-01 00:00 UTC in unix seconds: a path whose earliest estimated
/// opening is on or after it is refused, with no override.
pub const PAST_2140_UNIX: i128 = 5_396_284_800;

/// The first line of the refusal that `--accept-late-unlock` overrides.
pub const LATE_UNLOCK_HEAD: &str = "paths that open in 2046 or later, by the earliest estimate:";

/// Why the `--accept-late-unlock` refusal exists.
pub const LATE_UNLOCK_WHY: &str = "a path that opens that late locks its coins for decades, which is more often a mistyped lock, anchor, delta or shift than a plan";

/// The first line of the refusal no flag overrides.
pub const PAST_2140_HEAD: &str =
    "paths that open after the year 2140, by the earliest estimate (no flag accepts these):";

/// Why the refusal no flag overrides exists.
pub const PAST_2140_WHY: &str = "nobody can plan for keys, signers and heirs to spend coins locked past 2140, so this refusal has no override";

/// A path whose earliest estimated opening is on or after 2046-01-01.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatePath {
    /// The slot.
    pub slot: usize,
    /// The earliest estimated opening, unix seconds.
    pub opens: i128,
    /// The path's opening line, as `create` prints it on stdout.
    pub line: String,
}

/// Every path of every row at epoch `e` for a deposit at the tip whose
/// earliest estimated opening is on or after 2046-01-01 ([`LATE_UNLOCK_UNIX`]),
/// slots in order and a slot's paths in print order.
pub fn late_paths(ev: &Evaluator, e: u64, tip: Tip) -> Result<Vec<LatePath>, Error> {
    let mut out = Vec::new();
    for slot in 0..ev.slot_count() {
        for (p, q) in ev.member_key_sets(e, slot)? {
            let (line, opens) = path_opening(&p, &q.path_text(&p), tip);
            if let Some(opens) = opens.filter(|u| *u >= LATE_UNLOCK_UNIX) {
                out.push(LatePath { slot, opens, line });
            }
        }
    }
    Ok(out)
}

/// The refusal text of a path that opens after 2140 (spec §6 *Late unlocks
/// are refused*): head, one line per such path, "why: …", and no override
/// line, since no flag accepts it (a [`Verdict`] with no flag never
/// refuses, so the caller fails with this text). `None` when no path in
/// `late` opens that late.
pub fn past_2140_refusal(late: &[LatePath]) -> Option<String> {
    let mut lines = vec![PAST_2140_HEAD.to_owned()];
    lines.extend(
        late.iter()
            .filter(|l| l.opens >= PAST_2140_UNIX)
            .map(|l| format!("slot {}: {}", l.slot, l.line)),
    );
    if lines.len() == 1 {
        return None;
    }
    lines.push(format!("why: {PAST_2140_WHY}"));
    Some(lines.join("\n"))
}

/// The refusal `--accept-late-unlock` overrides: every path in `late` (the
/// caller has refused any after 2140 first).
pub fn late_unlock_verdict(late: &[LatePath]) -> Verdict {
    if late.is_empty() {
        return Verdict::new(Guard::LateUnlock, Outcome::Pass, Vec::new());
    }
    let mut lines = vec![LATE_UNLOCK_HEAD.to_owned()];
    lines.extend(late.iter().map(|l| format!("slot {}: {}", l.slot, l.line)));
    Verdict::new(Guard::LateUnlock, Outcome::Refuse, lines)
}

/// A path's relative wait, the longest of each kind (the path opens when
/// every lock has): "each UTXO's confirmation + 4,320 blocks (27 to 33 days)", with "and"
/// before a time wait; empty for a path with no relative lock (errata E51
/// "fix-list Minors and Nits", journey J2 F5).
pub fn relative_wait(locks: &[PathLock]) -> String {
    let most = |k: LockKind| locks.iter().filter(|l| l.kind == k).map(|l| l.value).max();
    let mut parts = Vec::new();
    if let Some(v) = most(LockKind::Blocks) {
        parts.push(format!(
            "each UTXO's confirmation + {}",
            crate::hot::blocks_wait_text(i128::from(v))
        ));
    }
    if let Some(v) = most(LockKind::Seconds) {
        parts.push(format!(
            "each UTXO's confirmation + {}",
            tip::count_noun(i128::from(v) * 512, "second")
        ));
    }
    parts.join(" and ")
}

/// The lock-up guardrail at `create` and `upgrade`: refused unless
/// `--lockup-slot`, printing per lock-up row when each path opens at the
/// first receivable epoch.
pub fn lockup_verdict(ev: &Evaluator, s: usize, ctx: &Ctx) -> Result<Verdict, Error> {
    if !is_lockup(ev, s)? {
        return Ok(Verdict::new(Guard::Lockup, Outcome::Pass, Vec::new()));
    }
    let first = ev
        .try_first_receivable_epoch(ctx.tip, ctx.lead)?
        .ok_or(Error::NoReceivableEpoch)?;
    let mut lines = vec![format!(
        "slot {s} is a lock-up: no path spends without a lock, while slot 0 has one"
    )];
    lines.extend(opening_lines(ev, first, s, ctx.tip)?);
    Ok(Verdict::new(Guard::Lockup, Outcome::Refuse, lines))
}

/// A lock-up window shorter than the lead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortWindow {
    /// The epoch.
    pub epoch: u64,
    /// The earliest-opening path's keys.
    pub earliest: BTreeSet<u8>,
    /// The keys of the path it does not open `--min-lead` before.
    pub other: BTreeSet<u8>,
    /// The window on the axis (other's opening at 9 minutes minus the
    /// earliest's at 11), below the lead.
    pub window: i128,
    /// The axis.
    pub axis: Axis,
}

/// The lock-up window of member (e, s) for a deposit at the tip (spec §6:
/// "the earliest-opening path at 11 minutes, the others at 9"): each path
/// locked at slot 0 that the earliest-opening path does not open at least
/// the lead before.
pub fn lockup_window(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    lead: Lead,
) -> Result<Vec<ShortWindow>, Error> {
    let mp = ev.member_paths(e, s)?;
    let sp = ev.reference_paths(e)?;
    let corr = correspond(&mp, &sp)?;
    let Some(earliest) = earliest_path(&mp, tip) else {
        return Ok(Vec::new());
    };
    let axis = axis_of(mp.iter().flat_map(|p| &p.locks));
    let t = tip_on(axis, tip);
    let first = opening(&earliest.locks, axis, Rate::Slow, tip).at(t);
    let need = match axis {
        Axis::Height => i128::from(lead.blocks),
        Axis::Time => i128::from(lead.seconds),
    };
    let mut out = Vec::new();
    for (m, p0) in corr {
        if std::ptr::eq(m, earliest) || p0.is_lockless() {
            continue;
        }
        let window = opening(&m.locks, axis, Rate::Fast, tip).at(t) - first;
        if window < need {
            out.push(ShortWindow {
                epoch: e,
                earliest: earliest.keys.clone(),
                other: m.keys.clone(),
                window,
                axis,
            });
        }
    }
    Ok(out)
}

/// The smallest safe gap of a lock-up row, in whole days (spec §6: "deposit
/// at least N days before the deadline"): the earliest-opening path's wait
/// at 11 minutes plus the lead, rounded up (*default*, errata E26).
pub fn safe_gap_days(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    lead: Lead,
) -> Result<i128, Error> {
    let mp = ev.member_paths(e, s)?;
    let wait = earliest_path(&mp, tip)
        .map(|p| {
            opening(&p.locks, Axis::Time, Rate::Slow, tip)
                .wait
                .unwrap_or(0)
        })
        .unwrap_or(0);
    let total = wait + i128::from(lead.seconds);
    Ok((total + 86_399).div_euclid(86_400))
}

/// The lock-up window guardrail at `create` and `upgrade`: over the row's
/// epochs, refused unless `--lockup-no-window`; prints the smallest safe gap.
pub fn lockup_window_verdict(ev: &Evaluator, s: usize, ctx: &Ctx) -> Result<Verdict, Error> {
    if !is_lockup(ev, s)? {
        return Ok(Verdict::new(Guard::LockupWindow, Outcome::Pass, Vec::new()));
    }
    let epochs = swept_epochs(ev, s, ctx)?;
    // One line per pair of paths (and axis), its epochs merged into ranges
    // and its windows into their least and greatest, as the reorder test
    // prints (errata E51 item 17; spec §6 L7994-7998 refuses "a lock-up
    // row"): never one line per epoch.
    type Pair = (BTreeSet<u8>, BTreeSet<u8>, Axis);
    let mut groups: Vec<(Pair, Vec<u64>, i128, i128)> = Vec::new();
    par::try_for_each_ordered(
        &epochs,
        |&e| lockup_window(ev, e, s, ctx.tip, ctx.lead).map(|ws| (e, ws)),
        |(e, ws)| {
            for w in ws {
                let key = (w.earliest, w.other, w.axis);
                match groups.iter_mut().find(|g| g.0 == key) {
                    Some(g) => {
                        // Two paths with the same keys at one epoch are one
                        // line's epoch once (review r1-N-2).
                        if g.1.last() != Some(&e) {
                            g.1.push(e);
                        }
                        g.2 = g.2.min(w.window);
                        g.3 = g.3.max(w.window);
                    }
                    None => groups.push((key, vec![e], w.window, w.window)),
                }
            }
            ControlFlow::Continue(())
        },
    )?;
    let mut lines: Vec<String> = groups
        .iter()
        .map(|((earliest, other, axis), es, lo, hi)| {
            let at = epochs_label(es);
            let window = if lo == hi {
                tip::fmt_int(*lo)
            } else {
                format!("{} to {}", tip::fmt_int(*lo), tip::fmt_int(*hi))
            };
            format!(
                "slot {s}, {at}: the {} path opens {window} {} before the {} path, less than \
                 --min-lead",
                keys_text(earliest),
                unit(*axis),
                keys_text(other)
            )
        })
        .collect();
    let outcome = if lines.is_empty() {
        Outcome::Pass
    } else {
        Outcome::Refuse
    };
    let first = epochs
        .iter()
        .copied()
        .find(|&e| ev.first_receivable_epoch(ctx.tip, ctx.lead) == Some(e));
    let gap = safe_gap_days(ev, first.unwrap_or(epochs[0]), s, ctx.tip, ctx.lead)?;
    lines.push(format!(
        "deposit at least {} days before the deadline",
        tip::fmt_int(gap)
    ));
    Ok(Verdict::new(Guard::LockupWindow, outcome, lines))
}

// ---- far locks --------------------------------------------------------------

/// A path's far-lock delay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FarPath {
    /// The path's keys.
    pub keys: BTreeSet<u8>,
    /// Its template leaves (the path's identity: two paths may share keys).
    pub leaves: BTreeSet<u32>,
    /// The epoch measured.
    pub epoch: u64,
    /// The delay on the axis (blocks or seconds).
    pub delay: i128,
    /// The axis.
    pub axis: Axis,
    /// Whether it reaches the threshold.
    pub far: bool,
}

/// The worst tip phase t* of epoch e on an axis (spec §6: "t* = min(given
/// tip, min over kinds k of D_k(e − 1) − L)", heights and times compared at
/// 600 s per block).
pub fn worst_tip(ev: &Evaluator, e: u64, tip: Tip, lead: Lead, axis: Axis) -> i128 {
    let mut t = tip_on(axis, tip);
    let prev = i128::from(e) - 1;
    for k in [AbsKind::Height, AbsKind::Time] {
        let (Some(a), Some(d)) = (ev.anchor(k), ev.delta(k)) else {
            continue;
        };
        let dk = i128::from(a) + prev * i128::from(d);
        let v = match k {
            AbsKind::Height => height_on(axis, dk - i128::from(lead.blocks), tip),
            AbsKind::Time => time_on(axis, dk - i128::from(lead.seconds), tip),
        };
        t = t.min(v);
    }
    t
}

/// Each path's far-lock delay at epoch e for a deposit at the tip (spec §6
/// "Far locks are made on purpose"): a shift by j > 0 counts j·Δ (a height
/// Δ on the time axis at 660 s, §6's threshold being 239,073 blocks at 11
/// minutes); a to-deadline or add-deadline lock is measured at t*
/// (`upgrade_zero`: the given tip, for `upgrade`'s epoch 0; vestigial since
/// spec PR 24: [`far_lock_verdict`] passes it true only on slot 0, where
/// every path pairs with itself and nothing is measured; kept for
/// `m9_guard_far_lock_tstar`, which calls this directly); any other lock
/// at the tip. A lock's delay is the largest, over a common rate ρ in
/// [540, 660] s, of its opening less slot 0's path's (errata E28).
pub fn far_delays(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    lead: Lead,
    upgrade_zero: bool,
) -> Result<Vec<FarPath>, Error> {
    let mp = ev.member_paths(e, s)?;
    let sp = ev.reference_paths(e)?;
    let mut out = Vec::new();
    for (m, p0) in correspond(&mp, &sp)? {
        if m.same_opening(p0) {
            continue;
        }
        let axis = axis_of(m.locks.iter().chain(&p0.locks));
        let at_tip = tip_on(axis, tip);
        let tstar = if upgrade_zero {
            at_tip
        } else {
            worst_tip(ev, e, tip, lead, axis)
        };
        let slot0 = pieces(&p0.locks, axis, tip);
        let mut delay: Option<i128> = None;
        for l in &m.locks {
            let d = match l.origin {
                LockOrigin::Shift(j) if j > 0 => {
                    let k = if l.kind == LockKind::Height {
                        AbsKind::Height
                    } else {
                        AbsKind::Time
                    };
                    let dk = i128::from(ev.delta(k).unwrap_or(0));
                    let per = match (axis, k) {
                        (Axis::Time, AbsKind::Height) => dk * Rate::Slow.seconds(),
                        _ => dk,
                    };
                    i128::from(j) * per
                }
                LockOrigin::Deadline(_) => {
                    max_gap(&[lock_piece(l, axis, tip)], &slot0, tstar)?.floor()
                }
                _ => max_gap(&[lock_piece(l, axis, tip)], &slot0, at_tip)?.floor(),
            };
            delay = Some(delay.map_or(d, |x| x.max(d)));
        }
        let delay = match delay {
            Some(d) => d,
            None => max_gap(&pieces(&m.locks, axis, tip), &slot0, at_tip)?.floor(),
        };
        let far = delay
            >= match axis {
                Axis::Height => FAR_LOCK_BLOCKS,
                Axis::Time => FAR_LOCK_SECONDS,
            };
        out.push(FarPath {
            keys: m.keys.clone(),
            leaves: m.leaves.clone(),
            epoch: e,
            delay,
            axis,
            far,
        });
    }
    Ok(out)
}

/// The far-lock guardrail at `create` and `upgrade`: refused unless
/// `--far-slot`; the refusal prints each far path's delay in years and its
/// opening date; every row prints each path's opening date at the first
/// receivable epoch.
pub fn far_lock_verdict(ev: &Evaluator, s: usize, ctx: &Ctx) -> Result<Verdict, Error> {
    let first = ev
        .try_first_receivable_epoch(ctx.tip, ctx.lead)?
        .ok_or(Error::NoReceivableEpoch)?;
    let dates = opening_lines(ev, first, s, ctx.tip)?;
    // Each far path's line leads, the row's opening dates after it (spec
    // §6 *Far locks*, PR 49 (7): the reason first).
    let mut lines = Vec::new();
    let mut far = false;
    for e in window_first_epochs(ev, s, ctx)? {
        let upgrade_zero = ctx.verb == Verb::Upgrade && e == 0 && first > 0;
        let named = ev.member_key_sets(e, s)?;
        for f in far_delays(ev, e, s, ctx.tip, ctx.lead, upgrade_zero)? {
            if !f.far {
                continue;
            }
            far = true;
            let date = named
                .iter()
                .map(|(p, _)| p)
                .find(|p| p.leaves == f.leaves)
                .map(|p| {
                    let axis = axis_of(&p.locks);
                    let at = opening(&p.locks, axis, Rate::Fast, ctx.tip).at(tip_on(axis, ctx.tip));
                    // A height above the tip is a band with its block, a
                    // time or a reached height the date as before.
                    if axis == Axis::Height && at > i128::from(ctx.tip.height) {
                        format!(
                            ", {} (block {})",
                            tip::band_text(at, ctx.tip),
                            tip::fmt_int(at)
                        )
                    } else {
                        format!(" (≈ {})", axis_date(axis, at, ctx.tip))
                    }
                })
                .unwrap_or_else(|| " (≈ )".to_owned());
            lines.push(format!(
                "the {} path opens {} years later than at slot 0{date}, epoch {e}",
                path_name(&named, &f.leaves, &f.keys),
                years_text(f.delay, f.axis)
            ));
        }
    }
    lines.extend(dates);
    let outcome = if far { Outcome::Refuse } else { Outcome::Pass };
    Ok(Verdict::new(Guard::FarLock, outcome, lines))
}

// ---- deadlines --------------------------------------------------------------

/// The deadline guardrail of member (e, s) at the tip (spec §6): every
/// absolute lock is printed with its date; one already past or closer than
/// the lead is refused unless `--accept-deadline`. A lock at least the lead
/// after the tip that is not past passes. A height lock at or below the tip
/// is "already past" under every lead, lead 0 included (final in the next
/// block; *Ranges and bounds*, E90). A time lock before the tip is "already
/// past"; one exactly at the tip passes at lead 0 (not yet final, BIP 113)
/// and is "closer than --min-lead" under a positive lead (E36, r50 I-1). A
/// height lock is compared with the tip's height, a time lock with its time. Locks `open` set are excluded only when
/// `open_consented` (`--open-slot` here, or the row's open-consent bit).
pub fn deadline_verdict(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    lead: Lead,
    open_consented: bool,
) -> Result<Verdict, Error> {
    let mut locks: BTreeMap<u32, PathLock> = BTreeMap::new();
    for p in ev.member_paths(e, s)? {
        for l in p.locks {
            if l.kind.is_absolute() {
                locks.insert(l.node, l);
            }
        }
    }
    let mut lines = Vec::new();
    let mut refuse = false;
    for l in locks.values() {
        if l.origin == LockOrigin::Open && open_consented {
            continue;
        }
        let v = i128::from(l.value);
        let (text, now, need) = match l.kind {
            LockKind::Height => (
                format!(
                    "deadline: height {} ({})",
                    tip::fmt_int(v),
                    tip::height_when(l.value, tip, l.origin == LockOrigin::Open)
                ),
                i128::from(tip.height),
                i128::from(lead.blocks),
            ),
            _ => (
                format!(
                    "deadline: time {} (≈ {})",
                    tip::fmt_int(v),
                    tip::format_date(l.value)
                ),
                i128::from(tip.time),
                i128::from(lead.seconds),
            ),
        };
        let past = match l.kind {
            LockKind::Height => v <= now,
            _ => v < now,
        };
        let line = if past {
            refuse = true;
            format!("{text}: already past")
        } else if v - now < need {
            refuse = true;
            format!("{text}: closer than --min-lead to the tip")
        } else {
            text
        };
        // Two lock nodes of one value are one deadline (errata E51
        // "fix-list Minors and Nits", journey J5 F14).
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    let outcome = if refuse {
        Outcome::Refuse
    } else {
        Outcome::Pass
    };
    Ok(Verdict::new(Guard::Deadline, outcome, lines))
}

// ---- the heir's scan --------------------------------------------------------

/// A horizon of `years` in blocks (9 minutes, 365.25-day years).
pub fn horizon_blocks(years: u32) -> i128 {
    i128::from(years) * BLOCKS_PER_YEAR
}

/// A horizon of `years` in seconds (365.25-day years).
pub fn horizon_seconds(years: u32) -> i128 {
    i128::from(years) * SECONDS_PER_YEAR
}

/// e_hi, the last epoch of the heir's default scan (spec §7 "Recovery"): per
/// kind with a deadline function, the first epoch whose `D_k(e)` lies beyond
/// the tip + the horizon + 180 days, capped at `E_k` (`E_k` when none does);
/// the largest, capped at the set's last valid epoch. 0 with no epoch axis.
/// On a shape with set peers (a set with addenda, spec §7 *Recovery*; J1
/// plan Q15; [`Evaluator::with_set_peers`]): the set-wide e_hi, the
/// largest of its own and each peer's, capped at its own last valid epoch.
pub fn e_hi(ev: &Evaluator, tip: Tip, horizon_years: u32) -> u64 {
    let own = shape_e_hi(ev, tip, horizon_years);
    if ev.set_peers().is_empty() || !ev.axis().has_axis() {
        return own;
    }
    let Some(last) = ev.set_last_valid_epoch() else {
        return own;
    };
    ev.set_peers()
        .iter()
        .map(|p| shape_e_hi(p, tip, horizon_years))
        .fold(own, u64::max)
        .min(last)
}

/// One shape's own e_hi: [`e_hi`] without set peers.
fn shape_e_hi(ev: &Evaluator, tip: Tip, horizon_years: u32) -> u64 {
    if !ev.axis().has_axis() {
        return 0;
    }
    let Some(set_last) = ev.set_last_valid_epoch() else {
        return 0;
    };
    let mut best: Option<u64> = None;
    for k in [AbsKind::Height, AbsKind::Time] {
        let (Some(a), Some(d)) = (ev.anchor(k), ev.delta(k)) else {
            continue;
        };
        let Some(last_k) = kind_last_epoch(ev, k) else {
            continue;
        };
        let target = match k {
            AbsKind::Height => {
                i128::from(tip.height) + horizon_blocks(horizon_years) + MARGIN_BLOCKS
            }
            AbsKind::Time => i128::from(tip.time) + horizon_seconds(horizon_years) + MARGIN_SECONDS,
        };
        let (a, d) = (i128::from(a), i128::from(d));
        let first_beyond = if a > target { 0 } else { (target - a) / d + 1 };
        let e_k = u64::try_from(first_beyond).unwrap_or(u64::MAX).min(last_k);
        best = Some(best.map_or(e_k, |b| b.max(e_k)));
    }
    best.unwrap_or(0).min(set_last)
}

/// The heir's default scan's size and duration (spec §7 "Batches by script
/// count": calls of at most 1,000,000 scripts, a probe call over indexes 900
/// … 999, about 145 µs per script plus 30 s per call).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanCost {
    /// Descriptors: epochs × S × 2 chains.
    pub descriptors: u64,
    /// Scripts at range 1000.
    pub scripts: u64,
    /// `scantxoutset` calls.
    pub calls: u64,
    /// Scripts of the probe call.
    pub probe_scripts: u64,
    /// Estimated seconds.
    pub seconds: u64,
}

/// The scan cost of `epochs` epochs of `slots` slots.
pub fn scan_cost(epochs: u64, slots: u64) -> ScanCost {
    let sat = |v: u128| u64::try_from(v).unwrap_or(u64::MAX);
    // Saturating: u64 · u64 · 2 · 1000 · 145 can pass u128 on absurd inputs.
    let descriptors = u128::from(epochs)
        .saturating_mul(u128::from(slots))
        .saturating_mul(2);
    let scripts = descriptors.saturating_mul(1_000);
    let calls = scripts.div_ceil(1_000_000);
    let seconds = scripts
        .saturating_mul(145)
        .div_ceil(1_000_000)
        .saturating_add(calls.saturating_mul(30));
    ScanCost {
        descriptors: sat(descriptors),
        scripts: sat(scripts),
        calls: sat(calls),
        probe_scripts: sat(descriptors.saturating_mul(100)),
        seconds: sat(seconds),
    }
}

/// The horizon guardrail of `current`, `member` and `address` (spec §6
/// "Members beyond the heir's default scan"): an epoch above e_hi at the tip
/// less 180 days is refused unless `--beyond-horizon`, which prints "an
/// heir's default scan will not find this; tell them to use `--horizon` or
/// `--exhaustive`". Never fires on an epoch-less card.
pub fn beyond_horizon_verdict(ev: &Evaluator, e: u64, tip: Tip, horizon_years: u32) -> Verdict {
    if !ev.axis().has_axis() {
        return Verdict::new(Guard::BeyondHorizon, Outcome::Pass, Vec::new());
    }
    let less = Tip {
        height: tip.height.saturating_sub(MARGIN_BLOCKS as i64),
        time: tip.time.saturating_sub(MARGIN_SECONDS as i64),
    };
    let hi = e_hi(ev, less, horizon_years);
    if e <= hi {
        return Verdict::new(Guard::BeyondHorizon, Outcome::Pass, Vec::new());
    }
    let mut v = Verdict::new(
        Guard::BeyondHorizon,
        Outcome::Refuse,
        vec![format!(
            "epoch {e} is beyond the heir's default scan: e_hi = {hi} at the tip less 180 days \
             (horizon {horizon_years} years)"
        )],
    );
    // `export` scans to e_hi at the tip itself; the hand-out limit stays 180
    // days behind it (spec §6), which the refusal says where they differ
    // (errata E51 "fix-list Minors and Nits"; journey J2 F17).
    let at_tip = e_hi(ev, tip, horizon_years);
    if at_tip > hi {
        v.lines.push(format!(
            "`export` at this tip scans epochs 0 … {at_tip}; a member is handed out only up to \
             e_hi at the tip less 180 days, so that a tip up to 180 days ahead of the real one \
             still hands out only members an heir's later scan finds (§6)"
        ));
    }
    v.on_override = vec![
        "an heir's default scan will not find this; tell them to use `--horizon` or \
         `--exhaustive`"
            .to_owned(),
    ];
    v
}

// ---- set end, anchors, deltas -----------------------------------------------

/// The set-end guardrail of `create` (spec §5): a slot (slot 0 too) whose last
/// in-range deadline lies before the tip plus the horizon, and a time delta
/// whose deadline function does, are refused unless `--accept-set-end`, which
/// prints the date and "funds at this row then leave by a new set, §7a".
pub fn set_end_verdict(ev: &Evaluator, tip: Tip, horizon_years: u32) -> Verdict {
    let mut lines = Vec::new();
    let mut over = Vec::new();
    let years = horizon_years;
    let time_end = kind_last_epoch(ev, AbsKind::Time);
    for s in 0..ev.slot_count() {
        let what = if s == 0 { "slot" } else { "row" };
        let Some(last) = ev.last_valid_epoch(s) else {
            continue;
        };
        let last_t = tip::fmt_int(i128::from(last));
        if ev.has_deadline_function(AbsKind::Height) {
            if let Some(d) = ev.deadline(AbsKind::Height, last) {
                if i128::from(d) < i128::from(tip.height) + horizon_blocks(years) {
                    // The date band for a height above the tip; a height the
                    // tip has reached keeps its date.
                    let (at_height, at_end) = if d > tip.height {
                        let band = tip::band_text(i128::from(d), tip);
                        (
                            band.clone(),
                            format!("height {}, {band}", tip::fmt_int(i128::from(d))),
                        )
                    } else {
                        let date = format!("≈ {}", tip::height_date(d, tip));
                        (date.clone(), date)
                    };
                    lines.push(format!(
                        "slot {s} ends at epoch {last_t} (height {}, {at_height}), before the tip \
                         plus the horizon ({years} years)",
                        tip::fmt_int(i128::from(d))
                    ));
                    over.push(format!(
                        "slot {s} ends at epoch {last_t} ({at_end}): funds at this {what} then leave \
                         by a new set, §7a"
                    ));
                    continue;
                }
            }
        }
        if ev.has_deadline_function(AbsKind::Time) && time_end.is_some_and(|t| last < t) {
            if let Some(d) = ev.deadline(AbsKind::Time, last) {
                if i128::from(d) < i128::from(tip.time) + horizon_seconds(years) {
                    let date = tip::format_date(d);
                    lines.push(format!(
                        "slot {s} ends at epoch {last_t} (time {}, ≈ {date}), before the tip plus \
                         the horizon ({years} years)",
                        tip::fmt_int(i128::from(d))
                    ));
                    over.push(format!(
                        "slot {s} ends at epoch {last_t} (≈ {date}): funds at this {what} then leave \
                         by a new set, §7a"
                    ));
                }
            }
        }
    }
    if let Some(end) = time_end {
        if let Some(d) = ev.deadline(AbsKind::Time, end) {
            if i128::from(d) < i128::from(tip.time) + horizon_seconds(years) {
                let date = tip::format_date(d);
                let latest = i128::from(tree::MAX_ABSOLUTE_LOCKTIME) - horizon_seconds(years);
                lines.push(format!(
                    "the time delta's deadlines end at epoch {end} (time {}, ≈ {date}), before \
                     the tip plus the horizon ({years} years): use heights (a time delta covers \
                     a {years}-year horizon only while the tip is before {})",
                    tip::fmt_int(i128::from(d)),
                    tip::format_date_i128(latest)
                ));
                over.push(format!(
                    "time locks end at epoch {end} (≈ {date}): funds at this row then leave by a \
                     new set, §7a"
                ));
            }
        }
    }
    if lines.is_empty() {
        return Verdict::new(Guard::SetEnd, Outcome::Pass, lines);
    }
    let mut v = Verdict::new(Guard::SetEnd, Outcome::Refuse, lines);
    v.on_override = over;
    v
}

/// The warning `create`, `upgrade`, `decode` and `current` always print
/// (spec §6 "Every set with an epoch axis ends"): each slot's last valid
/// epoch and its date (heights dated from `reference`, when given), or, on an
/// epoch-less card, [`epochless_never_ends`].
pub fn set_end_warning(ev: &Evaluator, reference: Option<Tip>) -> Verdict {
    if !ev.axis().has_axis() {
        return Verdict::new(
            Guard::SetEndWarning,
            Outcome::Warn,
            vec![epochless_never_ends(ev.slot_count())],
        );
    }
    // Each slot's text after "slot s", grouped so that slots alike are
    // said once (errata E51 "fix-list Minors and Nits", journeys J3 F12,
    // J5 F13): "slots 0-16 end at epoch 7,610 (…)".
    let mut said: Vec<(Vec<u64>, bool, String)> = Vec::new();
    let mut say = |s: usize, ends: bool, rest: String| match said
        .iter_mut()
        .find(|(_, e, r)| *e == ends && *r == rest)
    {
        Some((v, _, _)) => v.push(s as u64),
        None => said.push((vec![s as u64], ends, rest)),
    };
    for s in 0..ev.slot_count() {
        if ev.slot_refusal(s).is_some() {
            continue;
        }
        let Some(last) = ev.last_valid_epoch(s) else {
            say(s, false, String::new());
            continue;
        };
        let last_t = tip::fmt_int(i128::from(last));
        let mut parts = Vec::new();
        if let Some(d) = ev
            .deadline(AbsKind::Height, last)
            .filter(|d| AbsKind::Height.in_range(*d))
        {
            let mut p = format!("height {}", tip::fmt_int(i128::from(d)));
            if let Some(r) = reference {
                if d > r.height {
                    p.push_str(&format!(", {}", tip::band_text(i128::from(d), r)));
                } else {
                    p.push_str(&format!(", ≈ {}", tip::height_date(d, r)));
                }
            }
            parts.push(p);
        }
        if let Some(d) = ev
            .deadline(AbsKind::Time, last)
            .filter(|d| AbsKind::Time.in_range(*d))
        {
            parts.push(format!(
                "time {}, ≈ {}",
                tip::fmt_int(i128::from(d)),
                tip::format_date(d)
            ));
        }
        if parts.is_empty() {
            say(s, true, format!("at epoch {last_t}"));
        } else {
            say(s, true, format!("at epoch {last_t} ({})", parts.join("; ")));
        }
    }
    let lines = said
        .into_iter()
        .map(|(slots, ends, rest)| match (slots.as_slice(), ends) {
            ([s], true) => format!("slot {s} ends {rest}"),
            ([s], false) => format!("slot {s} has no valid epoch"),
            (_, true) => format!("slots {} end {rest}", epochs_text(&slots)),
            (_, false) => format!("slots {} have no valid epoch", epochs_text(&slots)),
        })
        .collect();
    Verdict::new(Guard::SetEndWarning, Outcome::Warn, lines)
}

/// The epoch-less text (spec §6: "one epoch (no delta): this set never ends,
/// and funds sent to it are found by scanning its S slots"), S written out.
pub fn epochless_never_ends(slots: usize) -> String {
    format!(
        "one epoch (no delta): this set never ends, and funds sent to it are found by scanning \
         its {slots} slot{}",
        if slots == 1 { "" } else { "s" }
    )
}

/// The anchor guardrail of `create` (spec §7 `create`): an anchor whose
/// `D_k(0)` is before the tip or beyond the tip plus the horizon is refused
/// unless `--accept-anchor`.
pub fn anchor_range_verdict(ev: &Evaluator, tip: Tip, horizon_years: u32) -> Verdict {
    let mut lines = Vec::new();
    for k in [AbsKind::Height, AbsKind::Time] {
        if template_has_after(ev, k) || !ev.has_deadline_function(k) {
            continue;
        }
        let Some(a) = ev.anchor(k) else {
            continue;
        };
        let (now, span, shown) = match k {
            AbsKind::Height => (
                i128::from(tip.height),
                horizon_blocks(horizon_years),
                if a > tip.height {
                    format!(
                        "the height anchor {} ({})",
                        tip::fmt_int(i128::from(a)),
                        tip::band_text(i128::from(a), tip)
                    )
                } else {
                    format!(
                        "the height anchor {} (≈ {})",
                        tip::fmt_int(i128::from(a)),
                        tip::height_date(a, tip)
                    )
                },
            ),
            AbsKind::Time => (
                i128::from(tip.time),
                horizon_seconds(horizon_years),
                format!(
                    "the time anchor {} (≈ {})",
                    tip::fmt_int(i128::from(a)),
                    tip::format_date(a)
                ),
            ),
        };
        let a = i128::from(a);
        if a < now {
            lines.push(format!("{shown} is before the tip"));
        } else if a > now + span {
            lines.push(format!(
                "{shown} is beyond the tip plus the horizon ({horizon_years} years)"
            ));
        }
    }
    let outcome = if lines.is_empty() {
        Outcome::Pass
    } else {
        Outcome::Refuse
    };
    Verdict::new(Guard::AnchorRange, outcome, lines)
}

/// A scan of `descriptors` descriptors in words, by `export`'s estimator,
/// the one `create`'s scan lines use (errata E54 R4-20).
fn scan_words(descriptors: u64) -> String {
    crate::export::duration_text(crate::export::descriptors_scan_seconds(descriptors))
}

/// The minimum-delta guardrail (spec §4): a delta below 16,384 blocks or
/// 9,830,400 s, anchor-only ones included, is refused unless `--small-delta`,
/// which prints the heir's resulting default and exhaustive scan times.
pub fn min_delta_verdict(ev: &Evaluator, tip: Tip, horizon_years: u32) -> Verdict {
    let lines = min_delta_lines(&ev.axis());
    if lines.is_empty() {
        return Verdict::new(Guard::MinDelta, Outcome::Pass, lines);
    }
    let slots = ev.slot_count() as u64;
    let hi = e_hi(ev, tip, horizon_years);
    let default = scan_cost(hi + 1, slots);
    let all = ev.last_existing_epoch().map_or(1, |l| l + 1);
    let full = scan_cost(all, slots);
    let mut v = Verdict::new(Guard::MinDelta, Outcome::Refuse, lines);
    v.on_override = vec![format!(
        "the heir's default scan: {} epochs, {} descriptors, {}; the exhaustive scan: {} epochs, \
         {} descriptors, {}",
        tip::fmt_int(i128::from(hi) + 1),
        tip::fmt_int(i128::from(default.descriptors)),
        scan_words(default.descriptors),
        tip::fmt_int(i128::from(all)),
        tip::fmt_int(i128::from(full.descriptors)),
        scan_words(full.descriptors)
    )];
    v
}

/// Δ as a duration (spec §6 *Δ as a duration*): a height delta is a band in
/// whole days, rounded half up, at 9.5 and 10.5 minutes per block ("1 epoch
/// ≈ 347 … 383 days" for 52,560 blocks); a time delta keeps days to one
/// decimal rounded half up (r43 M-5), "1 epoch ≈ 365.0 days"; a card with
/// both reads "1 epoch ≈ 347 … 383 days (heights), ≈ 365.0 days (times)".
pub fn delta_duration(axis: &EpochAxis) -> String {
    let h = axis.delta_height.map(|d| height_delta_band(i128::from(d)));
    let t = axis.delta_time.map(|d| time_delta_days(i128::from(d)));
    match (h, t) {
        (Some(h), Some(t)) => format!("1 epoch ≈ {h} days (heights), ≈ {t} days (times)"),
        (Some(d), None) | (None, Some(d)) => format!("1 epoch ≈ {d} days"),
        (None, None) => "one epoch (no delta)".to_owned(),
    }
}

/// A height delta's band in whole days, each edge rounded half up: "347 …
/// 383" for 52,560 blocks (x 570 s and x 630 s, over 86,400 s a day).
pub(crate) fn height_delta_band(blocks: i128) -> String {
    let days = |per: i128| tip::fmt_int(round_div(blocks * per, 86_400));
    format!(
        "{} … {}",
        days(tip::BAND_EARLY_SECONDS_PER_BLOCK),
        days(tip::BAND_LATE_SECONDS_PER_BLOCK)
    )
}

/// A time delta in days to one decimal, rounded half up: "365.0".
fn time_delta_days(seconds: i128) -> String {
    let tenths = round_div(seconds, 8_640);
    format!("{}.{}", tip::fmt_int(tenths / 10), tenths % 10)
}

// ---- warnings ---------------------------------------------------------------

/// `create`'s warning for a template `older()` under the short-delay
/// threshold (spec §6: "since slot 0 carries it as written").
pub fn template_short_older_warning(ev: &Evaluator) -> Verdict {
    let mut ids = Vec::new();
    ev.walk().root.lock_ids(&mut ids);
    let mut lines = Vec::new();
    for id in ids {
        if let Some(EBody::Lock(Lock::Older { kind, value })) =
            ev.walk().root.find(id).map(|n| &n.body)
        {
            let short = match kind {
                // "Under" is closed, at most the threshold (spec §6, r43
                // M-4): older(2016) warns.
                RelKind::Blocks => i128::from(*value) <= SHORT_DELAY_BLOCKS,
                RelKind::Time => {
                    512 * i128::from(*value) <= SHORT_DELAY_BLOCKS * Rate::Slow.seconds()
                }
            };
            if short {
                lines.push(format!(
                    "the template's older({}) is under the short-delay threshold (2,016 blocks): \
                     slot 0 carries it as written",
                    Lock::older_consensus(*kind, *value)
                ));
            }
        }
    }
    let outcome = if lines.is_empty() {
        Outcome::Pass
    } else {
        Outcome::Warn
    };
    Verdict::new(Guard::TemplateShortOlder, outcome, lines)
}

/// The least distance of slot 0's first date at which a set whose paths all
/// have one is warned about: two epochs of 52,560 blocks.
pub const EVERY_PATH_DATED_BLOCKS: i64 = 105_120;

/// The same for a time lock: two years of 365 days.
pub const EVERY_PATH_DATED_SECONDS: i64 = 63_072_000;

/// `create`'s and `upgrade`'s warning when every path of slot 0 has an
/// absolute lock and the first of them opens two years or more after the
/// tip (spec §6 "Nobody can move the coins for years"), at epoch `e`.
pub fn every_path_dated_warning(ev: &Evaluator, e: u64, tip: Tip) -> Result<Verdict, Error> {
    let mut first: Option<(i128, String)> = None;
    let mut far = true;
    for p in ev.member_paths(e, 0)? {
        let at = |k: LockKind| {
            p.locks
                .iter()
                .filter(|l| l.kind == k)
                .map(|l| l.value)
                .max()
        };
        let (h, t) = (at(LockKind::Height), at(LockKind::Time));
        far &= h.is_some_and(|h| h - tip.height >= EVERY_PATH_DATED_BLOCKS)
            || t.is_some_and(|t| t - tip.time >= EVERY_PATH_DATED_SECONDS);
        if !far {
            break;
        }
        let opens = match (h, t) {
            (Some(h), _) => (
                i128::from(h - tip.height) * i128::from(tip::DATE_SECONDS_PER_BLOCK),
                format!(
                    "height {} ({})",
                    tip::fmt_int(i128::from(h)),
                    tip::height_when(h, tip, false)
                ),
            ),
            (None, Some(t)) => (i128::from(t - tip.time), tip::format_date(t)),
            (None, None) => continue,
        };
        if first.as_ref().is_none_or(|f| opens.0 < f.0) {
            first = Some(opens);
        }
    }
    let (outcome, lines) = match first.filter(|_| far) {
        Some((_, when)) => (
            Outcome::Warn,
            vec![format!(
                "slot 0: every spending path has an after(): nobody can move a coin sent there \
                 before {when}, not even to a new kind of address; leave one path without an \
                 after() if these coins may have to move sooner"
            )],
        ),
        None => (Outcome::Pass, Vec::new()),
    };
    Ok(Verdict::new(Guard::EveryPathDated, outcome, lines))
}

/// The unlocked-path warning of `create` and `upgrade` (spec §6 "Unlocked
/// paths that a row locks"): each template path with no lock that some row
/// locks, by its keys and the rows that lock it.
pub fn unlocked_path_warning(ev: &Evaluator) -> Result<Verdict, Error> {
    let lines: Vec<String> = unlocked_paths(ev)?
        .into_iter()
        .map(|(keys, slots)| {
            format!(
                "the {} path has no lock at slot 0 and at every slot that does not lock it, so it \
                 spends at any time there; locked at {}",
                keys,
                slots_text(&slots)
            )
        })
        .collect();
    let outcome = if lines.is_empty() {
        Outcome::Pass
    } else {
        Outcome::Warn
    };
    Ok(Verdict::new(Guard::UnlockedPath, outcome, lines))
}

/// What `member` and `address` print at slot 0 of such a set: "unlocked
/// here: \<keys\>; locked at slots \<s…\>".
pub fn unlocked_here_lines(ev: &Evaluator) -> Result<Vec<String>, Error> {
    Ok(unlocked_paths(ev)?
        .into_iter()
        .map(|(keys, slots)| format!("unlocked here: {}; locked at {}", keys, slots_text(&slots)))
        .collect())
}

/// The minimum-deposit warning (spec §6): never a refusal.
pub fn min_deposit_verdict(largest_wu: u64, set: Option<u64>) -> Verdict {
    Verdict::new(
        Guard::MinDeposit,
        Outcome::Warn,
        vec![cost::min_deposit_line(largest_wu, set)],
    )
}

// ---- closing prints ---------------------------------------------------------

/// `upgrade`'s list of what to replace (spec §6 "Upgrade and old md1
/// copies"): the decodes line, the replace line, the keep line for the
/// (0, 0) md1 card `upgrade` printed, marked [`upgrade_md1_marking`] of set
/// `set_id`, in the form `printed` picks (journeys r5 R5-8(c)), and the
/// retire line.
pub fn upgrade_md1_lines(set_id: &str, printed: PrintedMd1<'_>) -> Vec<String> {
    let marked = format!("marked {}", upgrade_md1_marking(set_id));
    let keep = match printed {
        PrintedMd1::AddsFingerprints => format!(
            "keep only the (0, 0) md1 card printed above, beside each kit's re-mint lines, \
             {marked}; it declares fingerprints your md1 card lacks: engrave it for each kit and \
             retire every old copy"
        ),
        PrintedMd1::BitsOnly(cause) => format!(
            "keep only one (0, 0) md1 card, yours or the one printed above, beside each kit's \
             re-mint lines, {marked}; it differs from your md1 card only in its bits ({cause}): \
             either engraving re-mints the same card"
        ),
        PrintedMd1::Same => format!(
            "keep only the (0, 0) md1 card printed above, beside each kit's re-mint lines, \
             {marked}"
        ),
    };
    vec![
        "the old md1 still decodes as an ordinary wallet, and an heir holding only it recovers \
         member (0, 0) and nothing else"
            .to_owned(),
        "replace every copy of the md1 card, with heirs, executors and other locations, with this \
         mr1 card before the first deposit to any member other than (0, 0)"
            .to_owned(),
        keep,
        "retire the md1 only after `mr verify` passes".to_owned(),
    ]
}

/// How the (0, 0) md1 card `upgrade` printed differs from the given one
/// (spec §6 "Upgrade and old md1 copies", journeys r5 R5-8(c) and its
/// reviews r164 M-2, r165 N-1), from the P-differs check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintedMd1<'a> {
    /// It declares fingerprints the given md1 lacks: engrave it, retire
    /// every old copy.
    AddsFingerprints,
    /// It differs only in its bits, for this cause: either engraving
    /// re-mints the same card.
    BitsOnly(&'a str),
    /// P equals the given md1's bits.
    Same,
}

/// The marking of the (0, 0) md1 card each kit keeps beside its re-mint
/// lines (spec §6 "Upgrade and old md1 copies", journeys r5 R5-8(c)), with
/// its single quotes: `'(0, 0) md1 of set <id>: a re-mint input for the mr1
/// card, not a backup of this set on its own'`.
pub fn upgrade_md1_marking(set_id: &str) -> String {
    format!(
        "'(0, 0) md1 of set {set_id}: a re-mint input for the mr1 card, not a backup of this set \
         on its own'"
    )
}

/// The card's placeholder in a printed `mr` command: a plain word in
/// every shell, as `repair`'s NETWORK and DIGEST are (review r1-M-2).
pub const CARD_PLACEHOLDER: &str = "MR1_CARD";

/// The one-word placeholders of `mr`'s printed text that hold no `_` (a
/// placeholder with one, `MR1_CARD`, `THEIR_OWN_SEED`, `KEY_1`, is known by
/// it: no card, plate, seed or number holds a `_`; journeys r7 R7-11). Every
/// bare word `mr` prints in a command line is here (re-check r1 M-3:
/// `--lead LEAD`, `--funded-address ADDRESS`, `--witness-descriptor
/// DESCRIPTOR`, and the `CARD` of `--sibling CARD`, which the card parser
/// refuses first as seed-like: re-check r2 N-1). The single letters it prints for a number
/// (`--height H --time T --epoch E --slot S --index I`) are not: each is a
/// placeholder only as the whole value of its own flag
/// ([`printed_placeholder_for`]).
pub const PRINTED_PLACEHOLDERS: &[&str] = &[
    "HEIGHT",
    "TIME",
    "EPOCH",
    "SLOT",
    "INDEX",
    "NETWORK",
    "DIGEST",
    "SEEDS",
    "FILE",
    "XPUB",
    "PATH",
    "FP",
    "MD1",
    "PLATE",
    "DEVICE",
    "ADDRESS",
    "LEAD",
    "DESCRIPTOR",
    "CARD",
];

/// Whether `value` is a placeholder of `mr`'s printed text, pasted
/// unchanged (journeys r7 R7-11): one word of capitals, digits and `_`,
/// holding a `_` or named in [`PRINTED_PLACEHOLDERS`]. An upper-case card or
/// plate string holds no `_` and is on no list.
pub fn printed_placeholder(value: &str) -> bool {
    let t = value.trim();
    t.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && t.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && (t.contains('_') || PRINTED_PLACEHOLDERS.contains(&t))
}

/// [`printed_placeholder`], or the one `letter` `mr` prints for the flag
/// `value` was given to (`H` for `--height`): a letter is a placeholder only
/// as that flag's whole value, and a number never is one (re-check r1 M-3).
pub fn printed_placeholder_for(value: &str, letter: char) -> bool {
    printed_placeholder(value) || {
        let mut cs = value.trim().chars();
        cs.next() == Some(letter) && cs.next().is_none()
    }
}

/// The refusal of a pasted placeholder (journeys r7 R7-11): "this value is
/// a placeholder from `mr`'s printed text: put \<what\> there", behind the
/// caller's name for the place it was given in; `value` picks the
/// seat-check form only and is never printed.
pub fn placeholder_text(value: &str, what: &str) -> String {
    // A seat-check placeholder (`THEIR_KIT_SEAT_CHECKS`,
    // `EXECUTOR_KIT_SEAT_CHECKS`) stands for `--seat-check` arguments, each
    // with its flag, wherever it is pasted: its remedy is the same in every
    // position (review JF8-C r1 M-3, r2 M-2), so the one text is here and
    // `what` is not used for it.
    if value.trim().ends_with("_SEAT_CHECKS") {
        return "this value is a placeholder from `mr`'s printed text: in its place put the `--seat-check` arguments the kit notes or bag sheet give, each with its flag, or nothing when they give none".to_owned();
    }
    // The value is never printed: a bare listed word (`ADDRESS`, `DEVICE`)
    // is also a BIP-39 word, so it may be a seed's word typed in capitals;
    // each caller names the place it was given in.
    format!("this value is a placeholder from `mr`'s printed text: put {what} there")
}

/// What the unengraved-set print needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unengraved {
    /// The set id (hex).
    pub set_id: String,
    /// The card digest (hex).
    pub digest: String,
    /// The seeds' letters, one "every seed but L" line each, when extra
    /// plates were minted.
    pub extra_plate_seeds: Vec<char>,
    /// Non-English seeds: (seats, seed number, language).
    pub non_english: Vec<(Vec<u8>, usize, String)>,
    /// Whether the set replaces another.
    pub replaces_set: bool,
    /// The run's network, which each printed `mr verify` names.
    pub network: crate::Network,
    /// The given seeds with a passphrase: each one's records-only step
    /// ([`passphrase_seed_lines`]) follows every `mr verify --seeds` line it
    /// covers, the extra plates' included.
    pub passphrase_seeds: Vec<PassphraseSeed>,
    /// Whether the run has an heir whose card is sealed or with an
    /// executor (spec §5c *Heir card modes*): their seat-line check.
    pub closed_heirs: bool,
    /// Whether the run has a sealed heir: the bag-sealing clause and the
    /// digest line's parenthetical.
    pub sealed_heir: bool,
    /// Whether the run has an executor-mode heir (spec §6, journeys r5
    /// R5-12(a)): each executor checks its kit's plates before taking it.
    pub executor_heir: bool,
    /// Whether some seat the card does not key ([`crate::seating::untied_possible`];
    /// errata E57: a declared fingerprint does not tie a plate's xpub): the
    /// closing checklist then carries the seat-check step (spec §5c,
    /// journeys r6 R6-1).
    pub untied_possible: bool,
    /// Whether the co-signer and open-heir line prints `"THEIR_DEVICE_RECORD"`
    /// (spec §6 *Unengraved sets*, journeys r8 J4 §5): only where the card
    /// declares no fingerprint other than `00000000` for a seat a
    /// co-signer's or an open heir's seed fills and that holder's kit notes
    /// give no `--seat-check` value ([`crate::kits::closing_record_needed`]).
    pub device_record: bool,
    /// Whether some co-signer's or open heir's kit holds no mk1 plate and
    /// needs no device record, so the same line's `--keys
    /// THEIR_KIT_MK1_PLATES` is `--keys` with no value there, a usage error
    /// ([`crate::kits::closing_keys_may_be_empty`]): the line then says to
    /// leave `--keys` out (a spec-thread item, errata E58 "JF8
    /// run-what-you-print backfill"; the clause of §5c's "seat map
    /// unverified" check, JF8-C r1 I-1).
    pub keys_may_be_empty: bool,
    /// Each seat the card declares `00000000` for and does not key that a
    /// co-signer's or an open heir's seed fills, with its origin path as a
    /// record writes it (`270028'/1'/2'`): a line of its own after the
    /// shared co-signer line names the record in the form the card
    /// declares (spec §6, spec PR 69 (2), review r263 I-3;
    /// [`crate::kits::closing_zero_seats`]).
    pub zero_seats: Vec<(u8, String)>,
    /// Whether the run is a `--root` run (fold I; spec §6 "Unengraved
    /// sets"): the first line's opening reads "... and the `verify` line
    /// below passes", T20's form follows it, and the words prefix goes
    /// before T20 and before each extra-plate line.
    pub root: bool,
    /// Whether the run has an executor role with letters (W-14 stage 2,
    /// spec §6 *Unengraved sets*, errata E62 item 1): the co-signer and
    /// open-heir line's opening then reads "each co-signer, each executor
    /// with letters, and each heir whose card is open, runs".
    pub new_roles: bool,
    /// Whether the creator role lists no letters (W-14 stage 2, spec §5c *A
    /// refuge the creator holds no seat of*): off `--root`, the first line
    /// then reads "... `mr verify MR1_CARD --network <net> --set-id <id>
    /// --keys "KEY_1" "KEY_2"` passes ..." with no `--seeds SEEDS_YOU_HOLD`.
    pub seedless_creator: bool,
    /// Whether the card's only seed is L: every seat of the card takes the
    /// same seed, the hot seat's being its parent's
    /// ([`crate::kits::KitCard::seat_seed`]; W-14 stage 2, spec §5c *Extra
    /// plates*, Build impact (15)). Never read from `extra_plate_seeds`,
    /// which on a later card holds only its new seats' seeds. The extra-plate
    /// item then leaves `--seeds` and its value out.
    pub one_seed_card: bool,
}

/// The card check's opening, both forms (spec §6 *Unengraved sets*, errata
/// E101).
pub const CARD_CHECK_HEAD: &str = "`mr` cannot tell which seat a holder belongs at: a wrong plan or seat map mints a card, and a `--role` that swaps two letters mints kits, that pass every other check. So, before engraving";

/// The card check's role-table clause, both forms (spec §6 *Unengraved
/// sets*, errata E101).
pub const CARD_CHECK_PLAN: &str = "read the role table this run prints against your own plan: each seat's letter, and each holder's seeds, as you planned them";

/// The record item's end on a run that may be a re-mint: the digest it names
/// is the run's own, which a wrong re-mint passes too.
pub const RECORD_REMINT: &str =
    "; in a re-mint, only once the card check above passed with your kit's digest";

/// §6's card check (spec §6 *Unengraved sets*, errata E101): `mr` cannot tell
/// a first run from a re-mint, so every run prints both checks, the re-mint
/// check with the kit notes' digest (never `digest`, this run's own) and the
/// role table read against the plan. A `--root` run is never a re-mint, so
/// it prints the role-table half only.
pub fn card_check_line(network: crate::Network, digest: &str, root: bool) -> String {
    if root {
        format!("{CARD_CHECK_HEAD}, {CARD_CHECK_PLAN}")
    } else {
        format!(
            "{CARD_CHECK_HEAD}: if this run re-mints a lost card, check it with `mr verify {CARD_PLACEHOLDER} --network {network} --digest KIT_DIGEST`, KIT_DIGEST the card digest your kit notes give, never {digest}, the one this run prints, and if that check fails, engrave nothing, record nothing and correct the input that differs. On every run, {CARD_CHECK_PLAN}"
        )
    }
}

/// §6's line for a seat the card declares `00000000` for and does not key
/// (spec PR 69 (2)): its holder gives the record in the form the card
/// declares, whatever their kit's values.
pub fn zero_seat_line(seat: u8, path: &str) -> String {
    format!(
        "the holder of seat @{seat}'s seed gives, in place of THEIR_DEVICE_RECORD and whatever their kit's values, `\"[00000000/{path}]XPUB\"`, XPUB the xpub their signer exports at {path}, the record written with 00000000 in place of its fingerprint, as the card declares"
    )
}

/// The `--keys` values of a run over the extra plates: one quoted value for
/// each plate (errata E54 "Minors review fold r1" M3: several plates inside
/// one pair of quotes are refused by `--keys`, R4-4).
pub const EXTRA_PLATE_VALUES: &str = "\"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"";

/// What [`EXTRA_PLATE_VALUES`] stands for.
pub const EXTRA_PLATE_NOTE: &str =
    "EXTRA_PLATE_1, EXTRA_PLATE_2 and so on: one quoted value for each extra plate";

/// The closing print of `create` and `upgrade` (spec §6 "Unengraved sets").
/// The "unrecoverable until" line always names `--keys` (spec §5c: "always
/// with `--keys`").
pub fn unengraved_lines(u: &Unengraved) -> Vec<String> {
    unengraved_lines_chain(&[], u)
}

impl Unengraved {
    /// [`unengraved_lines`] of `self` with T20's `verify` line ending with
    /// \<chain cards\> of `chain` (spec §5e *It is that root's first card*:
    /// a new-root successor's `--supersedes` card and each `--card`, AT4's);
    /// `chain` empty gives [`unengraved_lines`] exactly.
    pub fn lines_on_chain(&self, chain: &[Vec<String>]) -> Vec<String> {
        unengraved_lines_chain(chain, self)
    }
}

/// [`unengraved_lines`] of a `--root` run on a successor (spec §5e *It is
/// that root's first card*): T20's `verify` line ends with \<chain cards\>
/// of `chain` (AT4's: the `--supersedes` card and each `--card`), through
/// [`crate::error::t20_line_chain`]; `chain` empty gives
/// [`unengraved_lines`] exactly.
pub fn unengraved_lines_chain(chain: &[Vec<String>], u: &Unengraved) -> Vec<String> {
    let id = &u.set_id;
    // Each `mr verify` runs as printed once its placeholders are filled:
    // the card is MR1_CARD, a plain word in every shell (`<mr1>` reads a
    // file), and the run's network is named, which a path-convention card
    // needs (errata E51 items 9, 10; review r1-M-1, r1-M-2).
    let v = format!("`mr verify {CARD_PLACEHOLDER} --network {}", u.network);
    // A later card: its other cards are given too, and the new seats' plates,
    // which alone name its wallets.
    let (card_arg, card_gloss) = if chain.is_empty() {
        ("", "")
    } else {
        (
            " --card CHAIN_CARD",
            ", CHAIN_CARD each other card of this set (one `--card CHAIN_CARD` each, its strings \
             together as one quoted value)",
        )
    };
    let plates = crate::chain_text::new_seat_plates(chain);
    let mut out = vec![format!("set id {id}")];
    if u.root {
        // Fold I, spec §6 "Unengraved sets": the opening names T20's line,
        // which follows after the words prefix (§7 `create` *Root mode:
        // day-0 checks*).
        out.push(crate::error::ROOT_OPENING.to_owned());
        out.push(crate::error::WORDS_PREFIX.to_owned());
        out.push(crate::error::t20_line_chain(
            &u.network.to_string(),
            id,
            chain,
        ));
    } else {
        out.push(format!(
            "this set is unrecoverable until this card is engraved and {v} --set-id {id}{} \
             --keys \"KEY_1\" \"KEY_2\"{card_arg}`{} passes, \
             {CARD_PLACEHOLDER} being this card's strings{} KEY_1, KEY_2 and so on the \
             record or plate of each seat, one quoted value each{card_gloss}{plates}",
            if u.seedless_creator { "" } else { " --seeds -" },
            if u.seedless_creator {
                ""
            } else {
                " (at its seeds prompt, SEEDS_YOU_HOLD)"
            },
            if u.seedless_creator {
                " and"
            } else {
                ", SEEDS_YOU_HOLD every seed your role lists, one seed per line (a seed with a \
                 passphrase adds `--passphrase-stdin N`, N its position among the seeds \
                 typed, and its passphrase on the line after the empty line that ends the \
                 seeds), and"
            }
        ));
    }
    out.push(format!(
        "{} runs {v} --seeds - \
             --keys THEIR_KIT_MK1_PLATES {}THEIR_KIT_SEAT_CHECKS{card_arg}` (at its seeds prompt, \
             THEIR_OWN_SEED){} at their kit, \
             THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments their kit notes give, each with \
             its flag{card_gloss}{plates}",
        if u.new_roles {
            "each co-signer, each executor with letters, and each heir whose card is open,"
        } else {
            "each co-signer, and each heir whose card is open,"
        },
        if u.device_record {
            "\"THEIR_DEVICE_RECORD\" "
        } else {
            ""
        },
        if u.keys_may_be_empty {
            ", leaving `--keys` and THEIR_KIT_MK1_PLATES out when their kit holds no mk1 plate,"
        } else {
            ""
        }
    ));
    for (i, p) in &u.zero_seats {
        out.push(zero_seat_line(*i, p));
    }
    // Spec §6, §5c *Heir card modes* (owner 2026-10-04): the seat-line
    // check, which reads no card; the sealing clause only where a bag is.
    if u.closed_heirs {
        out.push(format!(
            "each heir whose card is sealed or with an executor runs `mr verify --network {} \
             --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"` (at its seeds prompt, \
             THEIR_OWN_SEED) at their kit{}",
            u.network,
            if u.sealed_heir {
                ", without opening the bag; seal each heir's bag only after your own run above \
                 passes with that bag's mk1 plates in `--keys`"
                    .to_string()
            } else {
                String::new()
            }
        ));
    }
    // Spec §6 (*default*, journeys r5 R5-12(a)): an executor's kit is its
    // executor-mode heirs' only route to the card and plates, so its plates
    // are checked against the card before the executor takes it.
    if u.executor_heir {
        out.push(format!(
            "each executor runs {v} --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS{card_arg}` at \
             their kit before taking it: its mk1 plates are the only ones its executor-mode heirs \
             will have{card_gloss}{plates}"
        ));
    }
    for l in &u.extra_plate_seeds {
        // On a card whose only seed is L (Build impact (15)) the item leaves
        // `--seeds` and its value out: it types no words, so no words prefix
        // goes before it (§5c *Root mode*: the prefix goes before "every
        // closing-checklist line that types words"; architect w14s2-freeze).
        let seeds = if u.one_seed_card {
            String::new()
        } else {
            if u.root {
                out.push(crate::error::WORDS_PREFIX.to_owned());
            }
            " --seeds -".to_owned()
        };
        let at_prompt = if u.one_seed_card {
            String::new()
        } else {
            format!(" (at its seeds prompt, EVERY_SEED_BUT_{l})")
        };
        out.push(format!(
            "run {v}{seeds} --keys {EXTRA_PLATE_VALUES}`{at_prompt} before storing \
             them ({EXTRA_PLATE_NOTE}), and check each seat it prints against the plate's label"
        ));
    }
    out.extend(passphrase_seed_lines(u.network, &u.passphrase_seeds));
    for (seats, seed, lang) in &u.non_english {
        let seats: Vec<String> = seats.iter().map(|s| format!("@{s}")).collect();
        out.push(format!(
            "rehearse on signet a spend by the path of seat {} (seed {seed}, {lang}), on the \
             signer that will hold it",
            seats.join(", ")
        ));
    }
    out.push(card_check_line(u.network, &u.digest, u.root));
    out.push(format!(
        "record the set id {id} and the card digest {} in every kit, with the horizon and \
         own-wallet marks printed beside them, and check each kit's card with {v} --digest {}`{} \
         before the first deposit{}",
        u.digest,
        u.digest,
        if u.sealed_heir {
            " (a sealed heir's card by the creator before sealing its bag, and by the heir once \
             it is opened, §5c)"
        } else {
            ""
        },
        if u.replaces_set {
            " and before the old set is swept"
        } else {
            ""
        }
    ) + if u.root { "" } else { RECORD_REMINT });
    out.push(
        "`verify --keys` is part of minting for every card: it checks the plates against the card"
            .to_owned(),
    );
    out.push(
        "the last step before the first deposit: check the first `mr address` on a signer's \
         screen"
            .to_owned(),
    );
    out
}

/// A given seed with a BIP-39 passphrase, for the closing checklist's
/// step that names `--passphrase-stdin` (spec section 18 item 10 (c)); only
/// `seed` and `letter` are printed now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassphraseSeed {
    /// The seed's input position.
    pub seed: usize,
    /// Its letter.
    pub letter: char,
    /// The seats it fills.
    pub seats: Vec<u8>,
    /// The hot seat its child fills, when it is the hot child's parent.
    pub hot_seat: Option<u8>,
    /// Whether some holder is an heir whose card is sealed or with an
    /// executor (spec §6, §5c *Heir card modes*): that holder compares the
    /// signer's xpub with each seat-key line.
    pub closed_holder: bool,
    /// Whether some holder, the creator included, has a loose card and so
    /// runs `mr verify` at their kit. With `closed_holder`, the step gives
    /// each its own instruction (spec §6, per holder; review M-2).
    pub loose_holder: bool,
    /// The seats among `seats` the card declares `00000000` for and does
    /// not key, with their origin paths as a record writes them: the step
    /// names their record in the form the card declares (spec §6, spec PR
    /// 69 (2)).
    pub zero_seats: Vec<(u8, String)>,
    /// Its passphrase begins or ends with a space, a tab or a byte-order
    /// mark: the step adds `--passphrase-exact` (errata E196).
    pub exact: bool,
}

/// The closing checklist's step for each seed with a passphrase (spec
/// section 18 item 10 (c); errata E52 R2-7, journeys J4 N7, J6 N1 before
/// it): `mr verify` takes the passphrase with `--passphrase-stdin N`, so
/// the step says so and no other clause is printed (a `00000000` seat keeps
/// section 6's own line for every seed; a hot child derives from its parent
/// given with the passphrase). Printed after section 6's `--seeds` lines
/// ([`unengraved_lines`]), which stand.
pub fn passphrase_seed_lines(_network: crate::Network, seeds: &[PassphraseSeed]) -> Vec<String> {
    seeds
        .iter()
        .map(|p| {
            let exact = if p.exact {
                " and `--passphrase-exact`"
            } else {
                ""
            };
            format!(
                "seed {} (letter {}) has a passphrase: each `mr verify` run above that types seed {}, and each run of its holder's at their kit, adds `--passphrase-stdin N`{exact}, N its position among the seeds that run types, and takes its passphrase on the line after the empty line that ends the seeds",
                p.seed, p.letter, p.seed
            )
        })
        .collect()
}

// ---- helpers ----------------------------------------------------------------

/// The reference tip of the decode-time consent warning, which takes none:
/// the mainnet genesis block (a *default*, errata E26; it only converts
/// heights to times for a time-axis comparison, and the window covers every
/// deposit).
const GENESIS: Tip = Tip {
    height: 0,
    time: 1_231_006_505,
};

/// Whether a table is the `classic` preset (the duplicate-row rule's
/// exception).
fn is_classic(table: &SlotTable) -> bool {
    matches!(table, SlotTable::Preset(id) if *id == Preset::Classic.id())
}

/// Symbolic lock values for the duplicate-row rule: every `after()` is an
/// affine function of the epoch with slope Δ_k (or a constant, for `open`),
/// so two slots whose scripts agree at epochs 0 and 1 agree at every epoch.
/// The offset keeps every value above its kind's minimum, so no clamp can
/// make two different functions look equal.
struct Symbolic<'a> {
    ev: &'a Evaluator,
    e: i64,
}

impl LockValues for Symbolic<'_> {
    fn after_value(&self, kind: AbsKind, val: AfterVal) -> i64 {
        const OFFSET: i64 = 1 << 40;
        let d = self.ev.delta(kind).unwrap_or(0);
        match val {
            AfterVal::Template { h, shift } => OFFSET
                .saturating_add(i64::from(h))
                .saturating_add(self.e.saturating_add(shift).saturating_mul(d)),
            AfterVal::Deadline { j } => OFFSET
                .saturating_add(self.ev.anchor(kind).unwrap_or(0))
                .saturating_add(self.e.saturating_add(j).saturating_mul(d)),
            AfterVal::Open => -1,
        }
    }
}

/// The last epoch at which kind k's deadline function is in its range.
fn kind_last_epoch(ev: &Evaluator, k: AbsKind) -> Option<u64> {
    let (a, d) = (ev.anchor(k)?, ev.delta(k)?);
    if !k.in_range(a) {
        return None;
    }
    let max = match k {
        AbsKind::Height => tree::LOCKTIME_THRESHOLD - 1,
        AbsKind::Time => tree::MAX_ABSOLUTE_LOCKTIME,
    };
    let last = u64::try_from((max - a) / d).ok()?;
    Some(last.min(ev.last_existing_epoch()?))
}

/// Whether the template has an `after()` of kind k (its anchor is then the
/// template's, not the header's).
fn template_has_after(ev: &Evaluator, k: AbsKind) -> bool {
    let mut ids = Vec::new();
    ev.walk().root.lock_ids(&mut ids);
    ids.iter().any(|id| {
        matches!(
            ev.walk().root.find(*id).map(|n| &n.body),
            Some(EBody::Lock(Lock::After { kind, .. })) if *kind == k
        )
    })
}

/// A height on an axis: itself, or its time at 600 s per block from the tip.
fn height_on(axis: Axis, h: i128, tip: Tip) -> i128 {
    match axis {
        Axis::Height => h,
        Axis::Time => i128::from(tip.time) + (h - i128::from(tip.height)) * 600,
    }
}

/// A time on an axis: itself, or its height at 600 s per block from the
/// tip, rounded down.
fn time_on(axis: Axis, t: i128, tip: Tip) -> i128 {
    match axis {
        Axis::Time => t,
        Axis::Height => i128::from(tip.height) + (t - i128::from(tip.time)).div_euclid(600),
    }
}

/// The unit of an axis in the prints.
fn unit(axis: Axis) -> &'static str {
    match axis {
        Axis::Height => "blocks",
        Axis::Time => "s",
    }
}

/// The date of a point on an axis (heights at 9 minutes per block from the
/// tip).
pub(crate) fn axis_date(axis: Axis, v: i128, tip: Tip) -> String {
    match axis {
        Axis::Height => tip::format_date_i128(tip::height_time_i128(v, tip)),
        Axis::Time => tip::format_date_i128(v),
    }
}

/// A point on an axis for a site that prints a path's opening, "\<path\> opens
/// \<how\>, \<this\>": a height above the tip is "estimated between \<e\> and \<l\>
/// (block \<H\>)" (the date band, spec §11.2 *The date band, site by site*),
/// any other point "≈ \<date\>" as before.
fn axis_opening(axis: Axis, v: i128, tip: Tip) -> String {
    if axis == Axis::Height && v > i128::from(tip.height) {
        format!("{} (block {})", tip::band_text(v, tip), tip::fmt_int(v))
    } else {
        format!("≈ {}", axis_date(axis, v, tip))
    }
}

/// A point on an axis for a site that prints a deadline to deposit before:
/// a height above the tip is "block \<H\> (estimated between \<e\> and \<l\>)",
/// any other point its date.
fn axis_before(axis: Axis, v: i128, tip: Tip) -> String {
    if axis == Axis::Height && v > i128::from(tip.height) {
        format!("block {} ({})", tip::fmt_int(v), tip::band_text(v, tip))
    } else {
        axis_date(axis, v, tip)
    }
}

/// A point on an axis with its date: `height 1,260,000 (≈ 2029-04-02)`.
fn axis_value(axis: Axis, v: i128, tip: Tip) -> String {
    match axis {
        Axis::Height => format!("height {} (≈ {})", tip::fmt_int(v), axis_date(axis, v, tip)),
        Axis::Time => format!("time {} (≈ {})", tip::fmt_int(v), axis_date(axis, v, tip)),
    }
}

/// n / d rounded half up, for n ≥ 0 and d > 0.
fn round_div(n: i128, d: i128) -> i128 {
    (2 * n + d).div_euclid(2 * d)
}

/// A delay as years to one decimal, rounded half up (heights at 9 minutes
/// per block: 58,440 blocks a year).
pub(crate) fn years_text(delay: i128, axis: Axis) -> String {
    let per = match axis {
        Axis::Height => BLOCKS_PER_YEAR,
        Axis::Time => SECONDS_PER_YEAR,
    };
    let tenths = round_div(delay.max(0) * 10, per);
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// A wait for `member --for-spend`'s path list: on the height axis the block
/// count and its range ([`crate::hot::blocks_wait_text`], spec §17 row 4,
/// above a year too; `delay >= 1`, the caller's wait is above the tip); on
/// the time axis years to one decimal from a year, else whole days (hours
/// under a day, [`crate::hot::days_text`]), so a lock six days out is "6
/// days", never "0.0 years" (errata E52 R2-49).
pub(crate) fn wait_text(delay: i128, axis: Axis) -> String {
    if axis == Axis::Height {
        return crate::hot::blocks_wait_text(delay);
    }
    if round_div(delay.max(0) * 10, SECONDS_PER_YEAR) >= 10 {
        return format!("{} years", years_text(delay, axis));
    }
    crate::hot::days_text(delay.max(0))
}

/// A duration: `≈ 52 seconds`, `≈ 7 minutes`, `≈ 6 hours`, `≈ 3.9 days`.
pub fn fmt_duration(seconds: u64) -> String {
    let s = i128::from(seconds);
    if s < 120 {
        format!("≈ {s} seconds")
    } else if s < 7_200 {
        format!("≈ {} minutes", round_div(s, 60))
    } else if s < 172_800 {
        format!("≈ {} hours", round_div(s, 3_600))
    } else {
        let tenths = round_div(s * 10, 86_400);
        format!("≈ {}.{} days", tip::fmt_int(tenths / 10), tenths % 10)
    }
}

/// The minimum-delta refusal's lines of an axis (spec §4).
fn min_delta_lines(axis: &EpochAxis) -> Vec<String> {
    let suggested = format!(
        "suggested: {} blocks (or {} s)",
        tip::fmt_int(i128::from(SUGGESTED_DELTA_BLOCKS)),
        tip::fmt_int(i128::from(SUGGESTED_DELTA_SECONDS))
    );
    let mut out = Vec::new();
    if let Some(d) = axis.delta_height.filter(|d| *d < MIN_DELTA_BLOCKS) {
        out.push(format!(
            "delta_blocks {} is below the minimum of {} blocks ({}); {suggested}",
            tip::fmt_int(i128::from(d)),
            tip::fmt_int(i128::from(MIN_DELTA_BLOCKS)),
            delta_duration(&EpochAxis {
                delta_height: Some(d),
                ..EpochAxis::none()
            })
        ));
    }
    if let Some(d) = axis.delta_time.filter(|d| *d < MIN_DELTA_SECONDS) {
        out.push(format!(
            "delta_seconds {} is below the minimum of {} s ({}); {suggested}",
            tip::fmt_int(i128::from(d)),
            tip::fmt_int(i128::from(MIN_DELTA_SECONDS)),
            delta_duration(&EpochAxis {
                delta_time: Some(d),
                ..EpochAxis::none()
            })
        ));
    }
    out
}

/// Slots as text: `1, 3`.
/// Slots with their noun: "slot 3", "slots 1, 2" (errata E51 "fix-list
/// Minors and Nits": no "at slots 0").
fn slots_text(slots: &[usize]) -> String {
    let list = slots
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    if slots.len() == 1 {
        format!("slot {list}")
    } else {
        format!("slots {list}")
    }
}

/// A lockless slot-0 path by its quorum, and the rows that lock it.
type Unlocked = (String, Vec<usize>);

/// Each lockless slot-0 path some row locks, with the rows that lock it.
fn unlocked_paths(ev: &Evaluator) -> Result<Vec<Unlocked>, Error> {
    let slot0 = ev.shape_paths(0)?;
    let mut rows: Vec<Vec<Path>> = Vec::new();
    for s in 1..ev.slot_count() {
        rows.push(if ev.slot_refusal(s).is_some() {
            Vec::new()
        } else {
            ev.shape_paths(s)?
        });
    }
    let named = ev.member_key_sets(0, 0)?;
    let mut out = Vec::new();
    for p in slot0.iter().filter(|p| p.is_lockless() && !p.key_path) {
        let locked: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, paths)| {
                paths
                    .iter()
                    .any(|m| m.leaves == p.leaves && !m.is_lockless())
            })
            .map(|(i, _)| i + 1)
            .collect();
        if !locked.is_empty() {
            let keys = named
                .iter()
                .find(|(m, _)| m.leaves == p.leaves && m.is_lockless())
                .map_or_else(|| p.keys_text(), |(m, q)| q.path_text(m));
            out.push((keys, locked));
        }
    }
    Ok(out)
}

/// Where the open test takes its deposits.
#[derive(Debug, Clone, Copy)]
enum Deposits {
    /// A deposit at the tip.
    AtTip,
    /// Every deposit of the hand-out range (the reorder test's).
    Range(Lead),
    /// Every deposit from 0 on, no upper end (the decode-time warning).
    Window,
}

/// A wallet's last hand-out tip on an axis: the earliest of its absolute
/// locks (other than `open`'s) less the lead, a height lock less at least one
/// block (E90), converted at 600 s per block.
fn last_tip(paths: &[Path], axis: Axis, tip: Tip, lead: Lead) -> Option<i128> {
    paths
        .iter()
        .flat_map(|p| &p.locks)
        .filter(|l| l.kind.is_absolute() && l.origin != LockOrigin::Open)
        .map(|l| {
            let v = i128::from(l.value);
            match l.kind {
                LockKind::Height => height_on(axis, v - i128::from(lead.blocks.max(1)), tip),
                _ => time_on(axis, v - i128::from(lead.seconds), tip),
            }
        })
        .min()
}

/// The hand-out range of member (e, s) on an axis (spec §6): from the tip
/// to the earlier of the two wallets' last hand-out tips (the one that has
/// one), never before the tip; the tip alone when neither has one.
fn handout_range(
    member: &[Path],
    slot0: &[Path],
    axis: Axis,
    tip: Tip,
    lead: Lead,
) -> (i128, i128) {
    let lo = tip_on(axis, tip);
    let hi = match (
        last_tip(member, axis, tip, lead),
        last_tip(slot0, axis, tip, lead),
    ) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => lo,
    };
    (lo, hi.max(lo))
}

/// The largest short-delay threshold on an axis over the common rates: 2,016
/// blocks, or 2,016 · 660 s (a bound for [`window_end`]; the test itself
/// takes [`threshold_piece`]).
fn threshold_bound(axis: Axis) -> i128 {
    match axis {
        Axis::Height => SHORT_DELAY_BLOCKS,
        Axis::Time => SHORT_DELAY_BLOCKS * Rate::Slow.seconds(),
    }
}

/// The short-delay threshold on an axis as a piece of (t, ρ) (spec §6: 2016
/// blocks, or 2016 · ρ at the common rate on the time axis).
pub fn threshold_piece(axis: Axis) -> Piece {
    match axis {
        Axis::Height => Piece {
            a: 0,
            b: 0,
            c: SHORT_DELAY_BLOCKS,
        },
        Axis::Time => Piece {
            a: 0,
            b: SHORT_DELAY_BLOCKS,
            c: 0,
        },
    }
}

/// `p + q`, exactly.
fn plus(p: Piece, q: Piece) -> Result<Piece, Error> {
    let f = |x: i128, y: i128| x.checked_add(y).ok_or(Error::GuardArithmetic);
    Ok(Piece {
        a: f(p.a, q.a)?,
        b: f(p.b, q.b)?,
        c: f(p.c, q.c)?,
    })
}

/// The open test's decision for one member path against slot 0's (spec §6
/// "open test", decided by the region rule): the deposits where each clause
/// holds for some common rate, as infimum and supremum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenDecision {
    /// "Within the threshold of the deposit while slot 0's is not".
    pub short: Option<(Rat, Rat)>,
    /// "Earlier than slot 0's by more than the threshold".
    pub earlier: Option<(Rat, Rat)>,
}

impl OpenDecision {
    /// Whether the path is open at some deposit of the range.
    pub fn open(&self) -> bool {
        self.short.is_some() || self.earlier.is_some()
    }
}

/// The open test's decision function over the deposits `lo ..= hi`, the
/// pieces given directly: `m` the member path's, `s` slot 0's same path's.
pub fn open_decision(
    m: &[Piece],
    s: &[Piece],
    axis: Axis,
    lo: i128,
    hi: i128,
) -> Result<OpenDecision, Error> {
    let (short, earlier) = open_regions(m, s, threshold_piece(axis))?;
    Ok(OpenDecision {
        short: span_any(&short, lo, hi)?,
        earlier: span_any(&earlier, lo, hi)?,
    })
}

/// The reorder test's decision function over the deposits `lo ..= hi`, the
/// pieces given directly: slot 0's P and Q (`p0`, `q0`, converted at 600 s)
/// and the member's (`pm`, `qm`, at a common ρ). The deposits where slot 0
/// has P first and the member's Q opens before its P for some ρ.
pub fn q_before_p(
    p0: &[Piece],
    q0: &[Piece],
    pm: &[Piece],
    qm: &[Piece],
    lo: i128,
    hi: i128,
) -> Result<Option<(Rat, Rat)>, Error> {
    span_any(&reorder_regions(p0, q0, pm, qm)?, lo, hi)
}

/// The reorder test's regions (errata E28): slot 0's P before its Q at 600
/// s (every piece of P0 below one piece of Q0), and the member's Q before
/// its P at a common ρ (every piece of Qm below one piece of Pm); one convex
/// region of (t, ρ) per choice of the two pieces.
fn reorder_regions(
    p0: &[Piece],
    q0: &[Piece],
    pm: &[Piece],
    qm: &[Piece],
) -> Result<Regions, Error> {
    let fix = |v: &[Piece]| -> Result<Vec<Piece>, Error> {
        v.iter()
            .map(|p| p.at_rate(Rate::Nominal.seconds()))
            .collect()
    };
    let (p0, q0) = (fix(p0)?, fix(q0)?);
    let mut regions: Regions = Vec::new();
    for qj in &q0 {
        for pl in pm {
            let mut r = Vec::with_capacity(p0.len() + qm.len());
            for pi in &p0 {
                r.push(lt(*pi, *qj, 0)?);
            }
            for qk in qm {
                r.push(lt(*qk, *pl, 0)?);
            }
            regions.push(r);
        }
    }
    Ok(regions)
}

/// A union of convex regions of the deposit and the common rate.
type Regions = Vec<Vec<Cons>>;

/// The open test's regions for a member path's pieces `m` against slot 0's
/// `s`, with the threshold `thr` (2016 blocks, or 2016 · ρ on the time
/// axis: [`threshold_piece`]), as spec §6's region rule writes them:
/// "short", the member within the threshold of the deposit (closed: ∀i m_i
/// ≤ t + thr) while slot 0's is not (strict: ∃k s_k > t + thr), and
/// "earlier", the member before slot 0's by more than the threshold
/// (strict: ∃k ∀i m_i + thr < s_k). Each is a union of convex regions of the
/// deposit and the common rate, one per piece of slot 0's that is the
/// larger.
fn open_regions(m: &[Piece], s: &[Piece], thr: Piece) -> Result<(Regions, Regions), Error> {
    let k = plus(Piece::DEPOSIT, thr)?;
    let mut short = Vec::new();
    let mut earlier = Vec::new();
    for sj in s {
        let mut r = Vec::with_capacity(m.len() + 1);
        for mi in m {
            r.push(le(*mi, k, 0)?);
        }
        r.push(lt(k, *sj, 0)?);
        short.push(r);
        let mut r = Vec::with_capacity(m.len());
        for mi in m {
            r.push(lt(plus(*mi, thr)?, *sj, 0)?);
        }
        earlier.push(r);
    }
    Ok((short, earlier))
}

/// A deposit past every point where the open test can change, for the
/// window with no upper end: beyond it every comparison is constant.
fn window_end(all: &[Piece], thr: i128) -> Result<i128, Error> {
    let mut m: i128 = thr.abs();
    for p in all {
        let x =
            p.c.checked_abs()
                .zip(
                    p.b.checked_abs()
                        .and_then(|b| b.checked_mul(crate::paths::RATE_MAX)),
                )
                .and_then(|(c, b)| c.checked_add(b))
                .ok_or(Error::GuardArithmetic)?;
        m = m.checked_add(x).ok_or(Error::GuardArithmetic)?;
    }
    m.checked_mul(2)
        .and_then(|x| x.checked_add(1))
        .ok_or(Error::GuardArithmetic)
}

/// The open test of member (e, s) over `deposits`, at a common block rate:
/// a path is open at a deposit when the test holds for some rate in [540,
/// 660] s (errata E28).
fn open_test(
    ev: &Evaluator,
    e: u64,
    s: usize,
    tip: Tip,
    deposits: Deposits,
) -> Result<Vec<OpenPath>, Error> {
    let mp = ev.member_paths(e, s)?;
    let sp = ev.reference_paths(e)?;
    let mut out = Vec::new();
    for (m, p0) in correspond(&mp, &sp)? {
        if m.same_opening(p0) {
            continue;
        }
        let axis = axis_of(m.locks.iter().chain(&p0.locks));
        let mpc = pieces(&m.locks, axis, tip);
        let spc = pieces(&p0.locks, axis, tip);
        let (short, earlier) = open_regions(&mpc, &spc, threshold_piece(axis))?;
        let (lo, hi, open_end) = match deposits {
            Deposits::AtTip => (tip_on(axis, tip), tip_on(axis, tip), None),
            Deposits::Range(lead) => {
                let (lo, hi) = handout_range(&mp, &sp, axis, tip, lead);
                (lo, hi, None)
            }
            Deposits::Window => {
                let all: Vec<Piece> = mpc.iter().chain(&spc).copied().collect();
                let end = window_end(&all, threshold_bound(axis))?;
                (0, end, Some(end))
            }
        };
        let sh = span_any(&short, lo, hi)?;
        let ea = span_any(&earlier, lo, hi)?;
        let all = match (sh, ea) {
            (Some(a), Some(b)) => (a.0.min(b.0), a.1.max(b.1)),
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => continue,
        };
        let inf = all.0.floor();
        let sup = match open_end {
            Some(end) if all.1 == Rat { n: end, d: 1 } => i128::MAX,
            _ => all.1.ceil(),
        };
        // What holds at the first open deposit: the print names that.
        let first = |x: Option<(Rat, Rat)>| x.is_some_and(|x| x.0 == all.0);
        out.push(OpenPath {
            keys: m.keys.clone(),
            epoch: e,
            short: first(sh),
            earlier: first(ea),
            axis,
            deposits: (inf, sup),
            // The date: the member's opening at 9 minutes per block.
            opens: max_at(&mpc, inf, crate::paths::RATE_MIN)?,
        });
    }
    Ok(out)
}

/// A consented row's hand-out print (spec §6 L4480-4482): each path of
/// member (e, s) that, for a deposit at the tip, opens within the
/// short-delay threshold of the deposit or earlier than slot 0's (by any
/// amount), each for some common rate (errata E28).
fn early_lines(ev: &Evaluator, e: u64, s: usize, tip: Tip) -> Result<Vec<String>, Error> {
    let named = ev.member_key_sets(e, s)?;
    let mp = ev.member_paths(e, s)?;
    let sp = ev.reference_paths(e)?;
    let mut out = Vec::new();
    for (m, p0) in correspond(&mp, &sp)? {
        if m.same_opening(p0) {
            continue;
        }
        let axis = axis_of(m.locks.iter().chain(&p0.locks));
        let thr = threshold_piece(axis);
        let t = tip_on(axis, tip);
        let mpc = pieces(&m.locks, axis, tip);
        let spc = pieces(&p0.locks, axis, tip);
        // The member within t + thr: closed, as the open test's.
        let k = plus(Piece::DEPOSIT, thr)?;
        let within: Vec<Cons> = mpc
            .iter()
            .map(|mi| le(*mi, k, 0))
            .collect::<Result<_, _>>()?;
        let (_, earlier) = open_regions(&mpc, &spc, thr)?;
        let mut before = Vec::new();
        for sj in &spc {
            before.push(
                mpc.iter()
                    .map(|mi| lt(*mi, *sj, 0))
                    .collect::<Result<Vec<_>, _>>()?,
            );
        }
        let how = if span(&within, t, t)?.is_some() {
            "within the short-delay threshold of the deposit"
        } else if span_any(&earlier, t, t)?.is_some() {
            "earlier than at slot 0 by more than the short-delay threshold"
        } else if span_any(&before, t, t)?.is_some() {
            "earlier than at slot 0 (by less than the short-delay threshold)"
        } else {
            continue;
        };
        out.push(format!(
            "the {} path opens {how}, {}: epoch {e}",
            path_name(&named, &m.leaves, &m.keys),
            axis_opening(axis, max_at(&mpc, t, crate::paths::RATE_MIN)?, tip)
        ));
    }
    Ok(out)
}

/// A member's path as every line names it, by its quorum
/// ([`Quorum::path_text`]): `named` is the member's paths with theirs,
/// `leaves` the path's identity, `keys` its keys.
fn path_name(named: &[(Path, Quorum)], leaves: &BTreeSet<u32>, keys: &BTreeSet<u8>) -> String {
    named
        .iter()
        .find(|(p, _)| p.leaves == *leaves)
        .map_or_else(|| keys_text(keys), |(p, q)| q.path_text(p))
}

/// The open test's path lines: one per path (by its keys), with the epochs
/// where it is open and its opening date at the first of them.
pub fn open_lines(found: &[OpenPath], tip: Tip) -> Vec<String> {
    // One group per (keys, reason): the date is that of the group's first
    // open epoch (errata E53 M-x: the epochs that differ in why they are open
    // were printed under the first epoch's reason).
    let mut groups: Vec<(&OpenPath, Vec<u64>)> = Vec::new();
    for o in found {
        match groups
            .iter_mut()
            .find(|g| g.0.keys == o.keys && g.0.short == o.short)
        {
            Some(g) => g.1.push(o.epoch),
            None => groups.push((o, vec![o.epoch])),
        }
    }
    groups.sort_by(|a, b| (a.1[0], &a.0.keys).cmp(&(b.1[0], &b.0.keys)));
    groups
        .into_iter()
        .map(|(o, epochs)| {
            let how = if o.short {
                "within the short-delay threshold of the deposit"
            } else {
                "earlier than at slot 0 by more than the short-delay threshold"
            };
            format!(
                "the {} path opens {how}, {}: {}",
                keys_text(&o.keys),
                axis_opening(o.axis, o.opens, tip),
                epochs_label(&epochs)
            )
        })
        .collect()
}

/// The deposit-to-deadline gaps of the deposits `dep` at epoch e: slot 0's
/// deadline D_k(e) on the axis (a height deadline converted at 600 s per
/// block when the card has no time deadline) less each end.
fn gaps(ev: &Evaluator, e: u64, axis: Axis, tip: Tip, dep: (i128, i128)) -> Option<(i128, i128)> {
    let d = match axis {
        Axis::Height => i128::from(ev.deadline(AbsKind::Height, e)?),
        Axis::Time => match ev.deadline(AbsKind::Time, e) {
            Some(t) => i128::from(t),
            None => height_on(axis, i128::from(ev.deadline(AbsKind::Height, e)?), tip),
        },
    };
    Some((d - dep.1, d - dep.0))
}

/// The reorder prints: one line per inversion, its epochs merged.
fn inversion_lines(all: &[Inversion]) -> Vec<String> {
    let mut groups: Vec<Inversion> = Vec::new();
    for i in all {
        match groups.iter_mut().find(|g| {
            (&g.first, &g.second, g.removal, g.axis) == (&i.first, &i.second, i.removal, i.axis)
        }) {
            Some(g) => {
                g.epochs.extend(i.epochs.iter().copied());
                g.gaps = match (g.gaps, i.gaps) {
                    (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
                    (a, b) => a.or(b),
                };
            }
            None => groups.push(i.clone()),
        }
    }
    groups
        .iter()
        .map(|g| {
            let gaps = g.gaps.map_or(String::new(), |(lo, hi)| {
                format!(
                    ", deposit-to-deadline gaps {} to {} {}",
                    tip::fmt_int(lo),
                    tip::fmt_int(hi),
                    unit(g.axis)
                )
            });
            if g.removal {
                format!(
                    "the row removes every path opening before the {} path at slot 0 (the {} \
                     path): {}{gaps}",
                    keys_text(&g.first),
                    keys_text(&g.second),
                    epochs_label(&g.epochs)
                )
            } else {
                format!(
                    "the {} path opens before the {} path, which opens first at slot 0: \
                     {}{gaps}",
                    keys_text(&g.second),
                    keys_text(&g.first),
                    epochs_label(&g.epochs)
                )
            }
        })
        .collect()
}

/// The member path that opens first for a deposit at the tip, at the
/// nominal 10 minutes (the lock-up window's choice).
fn earliest_path(paths: &[Path], tip: Tip) -> Option<&Path> {
    let axis = axis_of(paths.iter().flat_map(|p| &p.locks));
    let t = tip_on(axis, tip);
    paths
        .iter()
        .min_by_key(|p| opening(&p.locks, axis, Rate::Nominal, tip).at(t))
}

/// `--hot-cold-seed`'s test and the hot seat's checks over every shape of a
/// card (spec §6 *Per shape*: "`--hot-cold-seed` stays card-wide"; spec §5c
/// L3782): [`crate::hot::hot_cold_guard`]'s, with each shape's single-key
/// seats and quorum seats taken in card seats, so one seed alone on a short
/// path in one shape and inside a multi-key quorum in another is found.
/// `shapes` are each shape's evaluator and the card seat of its own `@j`;
/// `seats` and `hot_seat` are card seats. A one-shape card gives exactly
/// [`crate::hot::hot_cold_guard`]'s result.
pub fn hot_cold_guard_card(
    shapes: &[(&Evaluator, Vec<u8>)],
    seats: &[crate::hot::SeatKey],
    hot_seat: Option<u8>,
    accept: bool,
    ctx: &Ctx,
) -> Result<Vec<String>, Error> {
    use md_codec::tree::InternalKey;
    if let Some(h) = hot_seat {
        let hk = seats.get(usize::from(h)).cloned().unwrap_or_default();
        if let Some(l) = hk.letter {
            if let Some(i) =
                (0..seats.len()).find(|&i| i != usize::from(h) && seats[i].letter == Some(l))
            {
                return Err(Error::HotLetterOtherSeat {
                    letter: crate::header::letter_char(l),
                    seat: i as u8,
                });
            }
        }
        for (ev, map) in shapes {
            if let crate::tree::EBody::Tr {
                internal_key: InternalKey::Slot(i),
                ..
            } = ev.walk().root.body
            {
                if map.get(usize::from(i)) == Some(&h) {
                    return Err(Error::HotInternalKey(h));
                }
            }
        }
    }
    hot_cold_verdict(hot_cold_hits(shapes, seats, ctx)?, accept)
}

/// `--hot-cold-seed`'s test over the live chain (owner ruling 2026-11-24): a
/// new addendum's shapes `new` with those of the live cards given, `given`.
/// What the given cards have by themselves was accepted when they were made
/// and is not asked for again. A given shape with no receivable epoch left
/// takes no part: nothing new is received on it. Seats are card seats, which
/// a chain's cards share.
pub fn hot_cold_guard_chain(
    given: &[(&Evaluator, Vec<u8>)],
    new: &[(&Evaluator, Vec<u8>)],
    seats: &[crate::hot::SeatKey],
    accept: bool,
    ctx: &Ctx,
) -> Result<Vec<String>, Error> {
    let mut shapes: Vec<(&Evaluator, Vec<u8>)> = Vec::new();
    for (ev, map) in given {
        match first_epochs(ev, ctx) {
            Ok(_) => shapes.push((*ev, map.clone())),
            Err(Error::NoReceivableEpoch) => {}
            Err(e) => return Err(e),
        }
    }
    let before = hot_cold_hits(&shapes, seats, ctx)?;
    shapes.extend(new.iter().cloned());
    let mut hits = hot_cold_hits(&shapes, seats, ctx)?;
    hits.retain(|h| !before.contains(h));
    hot_cold_verdict(hits, accept)
}

/// The refusal of the first of `hits`, or each one's line when the consent
/// is given.
fn hot_cold_verdict(hits: Vec<HotColdHit>, accept: bool) -> Result<Vec<String>, Error> {
    let mut lines = Vec::new();
    for (a, b, when) in hits {
        if !accept {
            return Err(Error::HotColdSeed {
                single: a,
                quorum: b,
                when,
            });
        }
        lines.push(format!(
            "`--hot-cold-seed`: seat @{a}'s seed alone spends {when}, and the same seed sits in a \
             multi-key quorum at seat @{b}: whoever holds its device holds that quorum key too"
        ));
    }
    Ok(lines)
}

/// A seat whose seed alone spends soon, the quorum seat with the same seed,
/// and when the first can spend.
type HotColdHit = (u8, u8, String);

/// Every [`HotColdHit`] of `shapes` taken together, by the single-key seat.
fn hot_cold_hits(
    shapes: &[(&Evaluator, Vec<u8>)],
    seats: &[crate::hot::SeatKey],
    ctx: &Ctx,
) -> Result<Vec<HotColdHit>, Error> {
    use crate::hot::same_seed;
    use crate::paths::{Rate, within_threshold};
    let none = BTreeSet::new();
    let mut singles: Vec<(u8, i128, String)> = Vec::new();
    let mut quorum: BTreeSet<u8> = BTreeSet::new();
    for (ev, map) in shapes {
        let card = |x: u8| map.get(usize::from(x)).copied().unwrap_or(x);
        for e in first_epochs(ev, ctx)? {
            let slow = ev.member_count(e, 0, Rate::Slow, ctx.tip)?;
            let fast = ev.member_count(e, 0, Rate::Fast, ctx.tip)?;
            let open = slow.value(&none);
            for x in slow.seats() {
                if slow.in_quorum(x) {
                    quorum.insert(card(x));
                }
                let alone = BTreeSet::from([x]);
                let v = slow.value(&alone);
                let below_empty = match (v, open) {
                    (Some(v), Some(o)) => v < o,
                    (Some(_), None) => true,
                    (None, _) => false,
                };
                if !below_empty || !within_threshold(v, Rate::Slow) {
                    continue;
                }
                let d = v.unwrap_or(0);
                let reading = fast.reading(&alone);
                let when = match reading.wait {
                    Some(w) if d > 0 && w > 0 => format!(
                        "after {}",
                        crate::hot::reading_wait_text(&reading, w, ctx.tip)
                    ),
                    _ => "now".to_owned(),
                };
                let c = card(x);
                match singles.iter_mut().find(|(s, _, _)| *s == c) {
                    Some(s) if s.1 > d => *s = (c, d, when),
                    Some(_) => {}
                    None => singles.push((c, d, when)),
                }
            }
        }
    }
    singles.sort_by_key(|(seat, _, _)| *seat);
    let mut hits = Vec::new();
    for (a, _, when) in &singles {
        let Some(sa) = seats.get(usize::from(*a)) else {
            continue;
        };
        let same =
            |b: &u8| seats.get(usize::from(*b)).and_then(|sb| same_seed(sa, sb)) == Some(true);
        let hit = quorum
            .iter()
            .copied()
            .find(|b| b != a && same(b))
            .or_else(|| quorum.contains(a).then_some(*a));
        let Some(b) = hit else {
            continue;
        };
        hits.push((*a, b, when.clone()));
    }
    Ok(hits)
}
