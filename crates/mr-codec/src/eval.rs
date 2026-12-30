//! The slot table and the member evaluator (spec §5 "Deriving a member",
//! §5a "The slot table").
//!
//! Rows are in-memory values here; their wire form is [`crate::rows::CardRows`]. For member
//! (e, s) the evaluator applies row s to the template as written, unit by
//! unit in original unit order, then its removals (`off`) last and innermost
//! first on the tree as already rewritten by the same row (step 1), gives
//! every absolute lock its value (step 2) and clamps (step 3). The branch is
//! `c = 2·(S·e + s)`.
//!
//! Row *structure* rules (an operation on a missing target, `off` on the root
//! unit, argument ranges, …) are [`check_op_structure`] and
//! [`check_op_argument`]: the evaluator applies them because it cannot give
//! such a row a meaning, and M5's decode side ([`crate::rows::resolve`]) and
//! row codec apply them to a card's rows. The row
//! check of a *member* (well-typed, non-malleable, no mixing, limits) is
//! M9's ([`crate::guard::row_check`]); [`member_analysis`] exposes what
//! rust-miniscript says.

use std::collections::HashSet;
use std::fmt;
use std::str::FromStr;

use md_codec::Descriptor;
use md_codec::tag::Tag;
use md_codec::tree::Node;

use crate::Error;
use crate::tree::{
    AbsKind, AfterVal, EBody, ENode, Ids, Lock, LockValues, RelKind, ScriptCtx, render_display,
    render_plain, to_md1, type_of,
};
use crate::walk::{Alt, Unit, UnitKind, Walk, alternatives, unit_walk};

/// The slot cap (spec §5: "A card declares S slots, 1 ≤ S ≤ 32").
pub const MAX_SLOTS: usize = 32;

/// md1's varint limit on a chain value (spec §5: "Chain values are capped at
/// md1's varint limit 2²⁹ − 1").
pub const MAX_CHAIN: u64 = (1 << 29) - 1;

/// The largest argument of shift, to-deadline and add-deadline (spec §4).
pub const MAX_J: i64 = 65_535;

/// One operation of a row on one unit (spec §5a "Rows"). Arguments are held
/// wide so that an out-of-range value can be represented and refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    /// Unchanged.
    Keep,
    /// The branch is removed.
    Off,
    /// Every `older()` value field v → `min(65535, max(1, ⌊v·2ᵏ⌋))`.
    Scale(i64),
    /// Every `older()` value field → v.
    SetWait(i64),
    /// Adds a block-based `older(v)`.
    AddWait(i64),
    /// Every `after()` moves j epochs.
    Shift(i64),
    /// Every lock → the minimum of its kind.
    Open,
    /// Every `after()` → `older()`.
    ToWait(i64),
    /// Every `older()` → `after()` at epoch offset e + j.
    ToDeadline(i64),
    /// Adds a height `after(D_height(e + j))`.
    AddDeadlineHeight(i64),
    /// Adds a time `after(D_time(e + j))`.
    AddDeadlineTime(i64),
}

impl Op {
    /// The 4-bit opcode (spec §5b: "off 0, scale 1, set-wait 2, add-wait 3,
    /// shift 4, open 5, to-wait 6, to-deadline 7, add-deadline-height 8,
    /// add-deadline-time 9"); keep has none (its mask bit is clear).
    pub fn opcode(self) -> Option<u8> {
        Some(match self {
            Op::Keep => return None,
            Op::Off => 0,
            Op::Scale(_) => 1,
            Op::SetWait(_) => 2,
            Op::AddWait(_) => 3,
            Op::Shift(_) => 4,
            Op::Open => 5,
            Op::ToWait(_) => 6,
            Op::ToDeadline(_) => 7,
            Op::AddDeadlineHeight(_) => 8,
            Op::AddDeadlineTime(_) => 9,
        })
    }

    /// The operation's name.
    pub fn name(self) -> &'static str {
        match self {
            Op::Keep => "keep",
            Op::Off => "off",
            Op::Scale(_) => "scale",
            Op::SetWait(_) => "set-wait",
            Op::AddWait(_) => "add-wait",
            Op::Shift(_) => "shift",
            Op::Open => "open",
            Op::ToWait(_) => "to-wait",
            Op::ToDeadline(_) => "to-deadline",
            Op::AddDeadlineHeight(_) => "add-deadline-height",
            Op::AddDeadlineTime(_) => "add-deadline-time",
        }
    }
}

/// The text form `name[:arg]`, signed arguments with an explicit `+`
/// (the spec writes `add-deadline-height:+1`). *Default* spelling of the
/// in-memory form; the card's form is M5's bits.
///
/// Zero carries no sign, by intent: a signed argument of 0 prints bare
/// (`to-deadline:0`, `shift:0`), and any other value prints its sign
/// (`to-deadline:+1`, `shift:-1`). The parser refuses `+0` and `-0`, and
/// accepts a positive value with or without its `+`; what this prints is
/// the spelling the vectors carry (test `m5_row_zero_argument_text`).
impl fmt::Display for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Op::Keep | Op::Off | Op::Open => f.write_str(self.name()),
            Op::SetWait(v) | Op::AddWait(v) | Op::ToWait(v) => write!(f, "{}:{v}", self.name()),
            Op::Scale(j)
            | Op::Shift(j)
            | Op::ToDeadline(j)
            | Op::AddDeadlineHeight(j)
            | Op::AddDeadlineTime(j) => {
                if *j > 0 {
                    write!(f, "{}:+{j}", self.name())
                } else {
                    write!(f, "{}:{j}", self.name())
                }
            }
        }
    }
}

impl FromStr for Op {
    type Err = Error;
    fn from_str(s: &str) -> Result<Op, Error> {
        let bad = || Error::RowSyntax(s.to_owned());
        let (name, arg) = match s.split_once(':') {
            Some((n, a)) => (n, Some(a)),
            None => (s, None),
        };
        // One spelling per value: decimal digits without leading zeros, a
        // sign only on the signed arguments (`+` optional there), never on 0.
        let digits = |a: &str| -> Result<i64, Error> {
            let ok = !a.is_empty()
                && a.bytes().all(|b| b.is_ascii_digit())
                && (a == "0" || !a.starts_with('0'));
            if !ok {
                return Err(bad());
            }
            a.parse().map_err(|_| bad())
        };
        let num = |a: Option<&str>| -> Result<i64, Error> { digits(a.ok_or_else(bad)?) };
        let signed = |a: Option<&str>| -> Result<i64, Error> {
            let a = a.ok_or_else(bad)?;
            let (neg, rest) = match a.as_bytes().first() {
                Some(b'+') => (false, &a[1..]),
                Some(b'-') => (true, &a[1..]),
                _ => return digits(a),
            };
            let v = digits(rest)?;
            if v == 0 {
                return Err(bad());
            }
            Ok(if neg { -v } else { v })
        };
        Ok(match name {
            "keep" if arg.is_none() => Op::Keep,
            "off" if arg.is_none() => Op::Off,
            "open" if arg.is_none() => Op::Open,
            "scale" => Op::Scale(signed(arg)?),
            "set-wait" => Op::SetWait(num(arg)?),
            "add-wait" => Op::AddWait(num(arg)?),
            "shift" => Op::Shift(signed(arg)?),
            "to-wait" => Op::ToWait(num(arg)?),
            "to-deadline" => Op::ToDeadline(signed(arg)?),
            "add-deadline-height" => Op::AddDeadlineHeight(signed(arg)?),
            "add-deadline-time" => Op::AddDeadlineTime(signed(arg)?),
            _ => return Err(bad()),
        })
    }
}

/// A row: one operation per unit, in unit order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Row(pub Vec<Op>);

impl Row {
    /// The all-keep row of U units (slot 0, the identity).
    pub fn identity(units: usize) -> Row {
        Row(vec![Op::Keep; units])
    }
}

impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.0.iter().map(Op::to_string).collect();
        f.write_str(&parts.join(" "))
    }
}

/// Whitespace-separated operations, e.g. `add-deadline-height:+1 keep`.
impl FromStr for Row {
    type Err = Error;
    fn from_str(s: &str) -> Result<Row, Error> {
        s.split_whitespace()
            .map(Op::from_str)
            .collect::<Result<Vec<_>, _>>()
            .map(Row)
    }
}

/// What the header gives the epoch axis (spec §3: `delta_blocks`,
/// `delta_seconds`, `anchor_height`, `anchor_time`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EpochAxis {
    /// `delta_blocks`.
    pub delta_height: Option<u32>,
    /// `delta_seconds`.
    pub delta_time: Option<u32>,
    /// `anchor_height` (used when the template has no height `after()`).
    pub anchor_height: Option<u32>,
    /// `anchor_time` (used when the template has no time `after()`).
    pub anchor_time: Option<u32>,
}

impl EpochAxis {
    /// No epoch axis (an epoch-less card).
    pub fn none() -> EpochAxis {
        EpochAxis::default()
    }

    /// Whether the header carries any delta.
    pub fn has_axis(&self) -> bool {
        self.delta_height.is_some() || self.delta_time.is_some()
    }
}

/// A tip for the first receivable epoch: the height and time `--height H
/// --time T` give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tip {
    /// Block height.
    pub height: i64,
    /// Unix time.
    pub time: i64,
}

/// The minimum lead, per kind in that kind's units (`--min-lead` converted by
/// the caller; the conversion from a duration is §6's, M9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lead {
    /// Blocks.
    pub blocks: i64,
    /// Seconds.
    pub seconds: i64,
}

/// One absolute lock of a member, valued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberLock {
    /// Its kind.
    pub kind: AbsKind,
    /// The value before the clamp (step 2).
    pub unclamped: i64,
    /// The value after the clamp (step 3).
    pub value: i64,
    /// Whether the clamp raised it (the member is then open, §6).
    pub clamped: bool,
    /// Whether the value is within its kind's range.
    pub in_range: bool,
    /// Whether the slot's row set it by `open`: its value is its kind's
    /// minimum at every epoch.
    pub open: bool,
}

/// One member (e, s).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Epoch e.
    pub epoch: u64,
    /// Slot s.
    pub slot: usize,
    /// The chain c = 2·(S·e + s); the member's use site is `/<c;c+1>/*`.
    pub chain: u32,
    /// The member's md1 tree in its **written form** (spec §5a "Cheapest
    /// form of an added lock"), in the card's stored numbering; `None` for an
    /// invalid member (see [`Member::tree`]).
    tree: Option<Node>,
    /// The member's script as text (`@i` keys, the card's numbering), its
    /// written form, constants sugared (spec §5a "No bare `0` or `1`"). For
    /// an invalid member it is display text only: each out-of-range
    /// `after()` is written `after(<out of range: <kind> <value>>)`, which is
    /// not miniscript.
    pub script: String,
    /// The checked form's md1 tree and text, when it differs from the
    /// written form (a lock add-wait or add-deadline inserted was lowered);
    /// `None` when the two are one.
    checked: Option<(Option<Node>, String)>,
    /// Its absolute locks, in pre-order.
    pub locks: Vec<MemberLock>,
    /// Whether every absolute lock is within its kind's range (spec §5
    /// "Member (e, s) is valid"). This is not the row check (well-typed,
    /// sane, no mixing), which is M9's: a valid member may still fail it.
    pub valid: bool,
    /// The units row s removes (`off`).
    pub removed_units: Vec<usize>,
}

impl Member {
    /// The member's **checked form** (spec §5a: "the row check judges it in
    /// that form"), which the row check reads; the same tree as
    /// [`Member::tree`] when no added lock was lowered. Refuses an invalid
    /// member as [`Member::tree`] does.
    pub fn checked_tree(&self) -> Result<&Node, Error> {
        match &self.checked {
            None => self.tree(),
            Some((tree, _)) => tree.as_ref().ok_or(Error::InvalidMember {
                epoch: self.epoch,
                slot: self.slot,
            }),
        }
    }

    /// The checked form's text ([`Member::script`] when the two are one).
    pub fn checked_script(&self) -> &str {
        match &self.checked {
            None => &self.script,
            Some((_, text)) => text,
        }
    }

    /// The member's md1 tree. An invalid member has none: a lock outside its
    /// kind's range cannot be written (a height at 500,000,000 or above would
    /// read as a time), so this refuses with [`Error::InvalidMember`].
    pub fn tree(&self) -> Result<&Node, Error> {
        self.tree.as_ref().ok_or(Error::InvalidMember {
            epoch: self.epoch,
            slot: self.slot,
        })
    }
}

/// How a slot's checked form is written (spec §5a "Cheapest form of an
/// added lock"): the checked tree, the first id a row's rewrite allocates
/// (every lock node at or above it is one the row inserted), and the id
/// allocator. [`crate::lower::written_form`] in production; a test may pass
/// another to exercise the written-form assertion.
pub type Lowering = fn(&ENode, u32, &mut Ids) -> ENode;

/// A slot's member shape: row s applied (e-independent).
#[derive(Debug, Clone)]
struct Shape {
    /// The checked form (spec §5a: the rewrites' result, which the row check
    /// judges).
    tree: ENode,
    /// The written form ([`crate::lower`]), when it differs from the checked.
    written: Option<ENode>,
    removed: Vec<usize>,
}

impl Shape {
    /// The written form: the member's script everywhere.
    fn written(&self) -> &ENode {
        self.written.as_ref().unwrap_or(&self.tree)
    }
}

/// The evaluator of one set: a template, its epoch axis and its slot table.
#[derive(Clone)]
pub struct Evaluator {
    walk: Walk,
    axis: EpochAxis,
    rows: Vec<Row>,
    /// Each slot's rewritten tree, or why the slot has none (a row that
    /// leaves no spending path, spec §5a L2487; P, not a decode rule).
    shapes: Vec<Result<Shape, Error>>,
    /// Deadline anchors A_k, by kind (height, time).
    anchor: [Option<i64>; 2],
    /// Deltas Δ_k, by kind.
    delta: [Option<i64>; 2],
    /// The row-wide reorder verdicts already computed, by (slot, marked,
    /// tip, lead): the verdict is a pure function of those and of this
    /// evaluator, and `create` asks for it twice per row (the guardrails and
    /// the kit notes) at about two seconds a row on a 16-unit table (errata
    /// E53 Minors review r1, M6).
    reorder_memo: ReorderMemo,
    /// How a checked form is written ([`crate::lower::lower_member`], or a
    /// test's).
    lowering: Lowering,
    /// S_total, the card's slots in all (spec §3 *Shapes*: chain
    /// `c = 2·(S_total·e + base_k + s)`); S on a card with no shape table.
    chain_slots: u64,
    /// base_k, this shape's first slot in the card's chain (0 for shape 0).
    chain_base: u64,
    /// The per-slot caches of the epoch sweeps ([`SlotCaches`]), shared by
    /// clones, which have the same inputs. Nothing mutates an evaluator after
    /// [`Evaluator::build`]; a future `&mut self` method must replace this
    /// `Arc` with a fresh one, or a clone would read entries for other
    /// inputs.
    caches: std::sync::Arc<SlotCaches>,
    /// The other shapes of this shape's set when the set has addenda (spec
    /// §7 *Recovery*; J1 plan Q15), [`Evaluator::with_set_peers`]; empty
    /// otherwise.
    set_peers: Vec<Evaluator>,
}

/// What an evaluator caches per slot for the epoch sweeps (plan
/// `design/PLAN_mr_guard_sweep_speed.md`, phase GS), and the test hooks'
/// counters. Each cell is a `OnceLock`, never a shared `Mutex`: after its one
/// initialisation it is read with a lock-free load, so the parallel sweeps'
/// workers ([`crate::par`]) do not serialise on it.
///
/// **Only results that are pure functions of (evaluator, s[, form]) may be
/// stored.** Anything that depends on context (a cancel flag, progress, a
/// tip) must bypass the cells, as a slot outside the table does: a stored
/// cancellation would be returned forever after.
#[derive(Default)]
pub(crate) struct SlotCaches {
    /// Slot s's path skeleton per form, indexed `[s][collapse as usize]`
    /// ([`crate::paths::Skeleton`]): `Ok(None)` when the slot's tree cannot
    /// have one (a duplicate node id), so its calls enumerate directly; the
    /// enumeration's `Err`, which is the same at every epoch.
    pub(crate) skeletons: Box<[[SkeletonCell; 2]]>,
    /// Slot s's [`crate::guard::open_somewhere`], `Err` included (the
    /// function is pure and deterministic).
    pub(crate) open: Box<[OpenCell]>,
    /// How many path enumerations the evaluator has run
    /// ([`Evaluator::path_enumerations`]).
    pub(crate) enumerations: std::sync::atomic::AtomicU64,
    /// How many `open_somewhere` sweeps the evaluator has run
    /// ([`Evaluator::open_sweeps`]).
    pub(crate) open_sweeps: std::sync::atomic::AtomicU64,
}

/// One `open_somewhere` cell of [`SlotCaches`].
pub(crate) type OpenCell = std::sync::OnceLock<Result<Option<bool>, Error>>;

/// One skeleton cell of [`SlotCaches`].
pub(crate) type SkeletonCell = std::sync::OnceLock<Result<Option<crate::paths::Skeleton>, Error>>;

impl SlotCaches {
    /// Empty cells for `slots` slots.
    fn new(slots: usize) -> SlotCaches {
        SlotCaches {
            skeletons: (0..slots).map(|_| Default::default()).collect(),
            open: (0..slots).map(|_| Default::default()).collect(),
            ..SlotCaches::default()
        }
    }
}

/// `{:?}` shows the evaluator and not the memo, whose contents depend on the
/// calls made so far (errata E53 Minors review fold r2, N5).
impl std::fmt::Debug for Evaluator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Evaluator")
            .field("walk", &self.walk)
            .field("axis", &self.axis)
            .field("rows", &self.rows)
            .field("shapes", &self.shapes)
            .field("anchor", &self.anchor)
            .field("delta", &self.delta)
            .finish_non_exhaustive()
    }
}

/// A reorder verdict's memo key: the slot, the mark, the verb (`upgrade`),
/// the tip, the lead, the horizon and `--check-all-epochs` (the sweep's
/// cap, spec §6 "How far `create` checks").
pub(crate) type ReorderKey = (usize, bool, bool, i64, i64, i64, i64, u32, bool);

/// See [`Evaluator`]: shared by clones, which have the same rows.
pub(crate) type ReorderMemo = std::sync::Arc<
    std::sync::Mutex<std::collections::HashMap<ReorderKey, (crate::guard::Verdict, Vec<u64>)>>,
>;

fn ki(k: AbsKind) -> usize {
    match k {
        AbsKind::Height => 0,
        AbsKind::Time => 1,
    }
}

const KINDS: [AbsKind; 2] = [AbsKind::Height, AbsKind::Time];

impl Evaluator {
    /// The memo of row-wide reorder verdicts ([`crate::guard::reorder_verdict`]).
    pub(crate) fn reorder_memo(&self) -> &ReorderMemo {
        &self.reorder_memo
    }

    /// How many reorder verdicts the evaluator holds (a test hook: the
    /// memo's size, errata E53 Minors review r1, M6).
    #[doc(hidden)]
    pub fn reorder_memo_len(&self) -> usize {
        self.reorder_memo.lock().map_or(0, |m| m.len())
    }

    /// The per-slot caches ([`SlotCaches`]).
    pub(crate) fn caches(&self) -> &SlotCaches {
        &self.caches
    }

    /// How many path enumerations this evaluator (and its clones) has run (a
    /// test hook, phase GS).
    #[doc(hidden)]
    pub fn path_enumerations(&self) -> u64 {
        self.caches
            .enumerations
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// How many `open_somewhere` sweeps this evaluator (and its clones) has
    /// run (a test hook, phase GS).
    #[doc(hidden)]
    pub fn open_sweeps(&self) -> u64 {
        self.caches
            .open_sweeps
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Builds the evaluator for `template` with `rows` for slots 1 … S − 1
    /// (slot 0, the identity, is never written), as a **writer** sees it:
    /// refuses S outside 1 … 32, a row of the wrong width, an operation the
    /// unit cannot take, a row that leaves no spending path (the first such
    /// slot, P: `create` and `upgrade` refuse it), and a lock kind with no
    /// delta. A decoded card goes through [`Evaluator::from_walk`], which
    /// keeps the other slots of a card with a no-path row.
    pub fn new(template: &Descriptor, axis: EpochAxis, rows: Vec<Row>) -> Result<Evaluator, Error> {
        let walk = unit_walk(template)?;
        Evaluator::build(walk, axis, rows, true, crate::lower::lower_member)
    }

    /// The evaluator of a template's walk, as **recovery** sees it: refuses
    /// what [`Evaluator::new`] refuses except a row that leaves no spending
    /// path, which is not a decode rule (spec §5a *Rows must yield valid
    /// members*: "These checks are **not** decode rules"; §4's warning names
    /// such a row, and recovery "derives every other member and names this
    /// one"). Such a slot is recorded
    /// ([`Evaluator::slot_refusal`]): its members are refused with
    /// [`Error::NoSpendingPath`], and every other slot derives.
    pub fn from_walk(walk: Walk, axis: EpochAxis, rows: Vec<Row>) -> Result<Evaluator, Error> {
        Evaluator::build(walk, axis, rows, false, crate::lower::lower_member)
    }

    /// [`Evaluator::new`] (`strict`, a writer) or [`Evaluator::from_walk`]
    /// (not `strict`, recovery) with another [`Lowering`]: a test hook for
    /// the written-form assertion (spec §5a, r147 I-2), which no verb calls.
    #[doc(hidden)]
    pub fn from_walk_lowered(
        walk: Walk,
        axis: EpochAxis,
        rows: Vec<Row>,
        strict: bool,
        lowering: Lowering,
    ) -> Result<Evaluator, Error> {
        Evaluator::build(walk, axis, rows, strict, lowering)
    }

    fn build(
        walk: Walk,
        axis: EpochAxis,
        rows: Vec<Row>,
        strict: bool,
        lowering: Lowering,
    ) -> Result<Evaluator, Error> {
        let s_count = rows.len() + 1;
        if s_count > MAX_SLOTS {
            return Err(Error::SlotCount(s_count));
        }
        // A zero delta has no epochs to step through (M4's header decoder
        // refuses one too; `EpochAxis` is also a public input).
        if axis.delta_height == Some(0) {
            return Err(Error::DeltaZero("height"));
        }
        if axis.delta_time == Some(0) {
            return Err(Error::DeltaZero("time"));
        }
        // Deadline anchors: the smallest template after() of the kind, else
        // the header's anchor (spec §5).
        let mut anchor = [
            axis.anchor_height.map(i64::from),
            axis.anchor_time.map(i64::from),
        ];
        let mut tmin: [Option<i64>; 2] = [None, None];
        let mut ids = Vec::new();
        walk.root.lock_ids(&mut ids);
        for id in ids {
            if let Some(EBody::Lock(Lock::After {
                kind,
                val: AfterVal::Template { h, .. },
            })) = walk.root.find(id).map(|n| &n.body)
            {
                let slot = &mut tmin[ki(*kind)];
                *slot = Some(slot.map_or(i64::from(*h), |m: i64| m.min(i64::from(*h))));
            }
        }
        for k in 0..2 {
            if tmin[k].is_some() {
                anchor[k] = tmin[k];
            }
        }
        let delta = [
            axis.delta_height.map(i64::from),
            axis.delta_time.map(i64::from),
        ];
        let mut ev = Evaluator {
            walk,
            axis,
            rows,
            shapes: Vec::new(),
            anchor,
            delta,
            reorder_memo: ReorderMemo::default(),
            lowering,
            chain_slots: 0,
            chain_base: 0,
            caches: std::sync::Arc::default(),
            set_peers: Vec::new(),
        };
        ev.chain_slots = ev.rows.len() as u64 + 1;
        let mut shapes = vec![Ok(Shape {
            tree: ev.walk.root.clone(),
            written: None,
            removed: Vec::new(),
        })];
        for (i, row) in ev.rows.iter().enumerate() {
            match ev.apply_row(i + 1, row) {
                Ok(shape) => shapes.push(Ok(shape)),
                // Recovery derives every other slot, skips this one and names
                // it (spec §5a: a row with no spending path, §4's warning; a
                // written form that fails where its checked form passes, an
                // implementation error, r148 M-4, skipped with no
                // descriptor).
                Err(
                    e @ (Error::NoSpendingPath { .. }
                    | Error::WrittenFormInvalid { .. }
                    | Error::WrittenFormInvalidSlot { .. }),
                ) if !strict => shapes.push(Err(e)),
                Err(e) => return Err(e),
            }
        }
        // Spec §4 (D): "a delta absent for a kind some slot produces" (a slot
        // with no path produces nothing).
        for shape in shapes.iter().flatten() {
            let mut ids = Vec::new();
            shape.tree.lock_ids(&mut ids);
            for id in ids {
                if let Some(EBody::Lock(Lock::After { kind, .. })) =
                    shape.tree.find(id).map(|n| &n.body)
                {
                    if ev.delta[ki(*kind)].is_none() {
                        return Err(Error::DeltaMissing(kind.as_str()));
                    }
                }
            }
        }
        // The caches' cells exist only once the shapes are final.
        ev.caches = std::sync::Arc::new(SlotCaches::new(shapes.len()));
        ev.shapes = shapes;
        Ok(ev)
    }

    /// The walk (units in order).
    pub fn walk(&self) -> &Walk {
        &self.walk
    }

    /// Why slot s has no members (only from [`Evaluator::from_walk`]): its
    /// row leaves no spending path, or the written form of every valid
    /// member fails its assertion ([`Error::WrittenFormInvalidSlot`], spec
    /// PR 41 (1)). `None` for a slot that derives, or one outside the table.
    pub fn slot_refusal(&self, s: usize) -> Option<&Error> {
        self.shapes.get(s).and_then(|r| r.as_ref().err())
    }

    /// The units.
    pub fn units(&self) -> &[Unit] {
        &self.walk.units
    }

    /// Slot s's rewritten tree (row s applied, locks unvalued), for the
    /// guardrails' path enumeration (M9). Refuses what [`Evaluator::member`]
    /// refuses of the slot alone.
    pub(crate) fn shape_tree(&self, s: usize) -> Result<&ENode, Error> {
        let slots = self.slot_count();
        match self.shapes.get(s) {
            None => Err(Error::SlotOutOfRange { slot: s, slots }),
            Some(Ok(shape)) => Ok(&shape.tree),
            Some(Err(e)) => Err(e.clone()),
        }
    }

    /// Slot s's written tree (spec §5a "Cheapest form of an added lock"),
    /// locks unvalued: the scripts the duplicate-row rule compares.
    pub(crate) fn written_tree(&self, s: usize) -> Result<&ENode, Error> {
        let slots = self.slot_count();
        match self.shapes.get(s) {
            None => Err(Error::SlotOutOfRange { slot: s, slots }),
            Some(Ok(shape)) => Ok(shape.written()),
            Some(Err(e)) => Err(e.clone()),
        }
    }

    /// The first id a row's rewrite allocates: every node with a smaller id
    /// is a node of the template as written.
    pub(crate) fn template_id_limit(&self) -> u32 {
        self.walk.next_id
    }

    /// Evaluation step 2 at epoch e for one `after()`, before the clamp.
    pub(crate) fn after_unclamped(&self, kind: AbsKind, val: AfterVal, e: u64) -> i64 {
        Values {
            ev: self,
            e: e as i64,
        }
        .after_value(kind, val)
    }

    /// Δ_k, when the header carries it.
    pub fn delta(&self, k: AbsKind) -> Option<i64> {
        self.delta[ki(k)]
    }

    /// S.
    pub fn slot_count(&self) -> usize {
        self.rows.len() + 1
    }

    /// The row of slot s (slot 0 is the identity).
    pub fn row(&self, s: usize) -> Row {
        if s == 0 {
            Row::identity(self.walk.units.len())
        } else {
            self.rows[s - 1].clone()
        }
    }

    /// The epoch axis.
    pub fn axis(&self) -> EpochAxis {
        self.axis
    }

    /// Whether the kind has a deadline function (its delta and an anchor).
    pub fn has_deadline_function(&self, k: AbsKind) -> bool {
        self.delta[ki(k)].is_some() && self.anchor[ki(k)].is_some()
    }

    /// The anchor A_k.
    pub fn anchor(&self, k: AbsKind) -> Option<i64> {
        self.anchor[ki(k)]
    }

    /// `D_k(e) = A_k + e·Δ_k`, in 64-bit arithmetic (spec §3: "`D_k(e)` is
    /// computed in 64-bit arithmetic"), checked: `None` when the kind has no
    /// deadline function or the value does not fit 64 bits (never a wrapped
    /// value). Every existing epoch (e < 2²⁸, Δ < 2³²) fits.
    pub fn deadline(&self, k: AbsKind, e: u64) -> Option<i64> {
        let a = self.anchor[ki(k)]?;
        let d = self.delta[ki(k)]?;
        i64::try_from(e).ok()?.checked_mul(d)?.checked_add(a)
    }

    /// The last epoch the index allows: ⌊2²⁸ / S_total⌋ − 1 (spec §5; §3
    /// *Shapes*: S_total ≤ 256, "last epoch ⌊2²⁸/256⌋ − 1 = 1,048,575").
    pub fn index_limit_epoch(&self) -> u64 {
        (1u64 << 28) / self.chain_slots - 1
    }

    /// This evaluator as shape k of a card of `s_total` slots in all whose
    /// shape k starts at slot `base` of the chain (spec §3 *Shapes*, §5:
    /// member (e, s) at `c = 2·(S_total·e + base + s)`). The one-shape,
    /// no-room card's values are S and 0, which [`Evaluator::from_walk`]
    /// sets. No cached value depends on the chain (the sweeps' caches are
    /// per slot and form), so the caches are kept.
    pub fn with_chain(mut self, s_total: u16, base: u16) -> Evaluator {
        self.chain_slots = u64::from(s_total).max(1);
        self.chain_base = u64::from(base);
        self
    }

    /// S_total and base_k ([`Evaluator::with_chain`]).
    pub fn chain_layout(&self) -> (u16, u16) {
        (
            u16::try_from(self.chain_slots).unwrap_or(u16::MAX),
            u16::try_from(self.chain_base).unwrap_or(u16::MAX),
        )
    }

    /// This shape with `peers` as its set peers (spec §7 *Recovery*, a set
    /// with addenda; J1 plan Q15): [`crate::guard::e_hi`] is then the
    /// largest of its own and every peer's, capped at its own last valid
    /// epoch, so every guardrail and scan that reads e_hi reads the
    /// set-wide one. Each peer's own peers are dropped. The reorder memo is
    /// replaced, since a sweep's cap reads e_hi (spec §6 *How far `create`
    /// checks*); the slot caches depend on no e_hi and are kept.
    pub fn with_set_peers(mut self, peers: Vec<Evaluator>) -> Evaluator {
        self.set_peers = peers
            .into_iter()
            .map(|mut p| {
                p.set_peers = Vec::new();
                p
            })
            .collect();
        self.reorder_memo = ReorderMemo::default();
        self
    }

    /// The set peers ([`Evaluator::with_set_peers`]); empty unless given.
    pub fn set_peers(&self) -> &[Evaluator] {
        &self.set_peers
    }

    /// Whether epoch e exists (spec §5: "within the index limit above and at
    /// least one deadline function `D_k(e)` the header carries is within its
    /// kind's range"; with no epoch axis exactly e = 0).
    pub fn epoch_exists(&self, e: u64) -> bool {
        if e > self.index_limit_epoch() {
            return false;
        }
        if !self.axis.has_axis() {
            return e == 0;
        }
        KINDS
            .iter()
            .any(|&k| self.deadline(k, e).is_some_and(|d| k.in_range(d)))
    }

    /// The last epoch that exists.
    pub fn last_existing_epoch(&self) -> Option<u64> {
        if !self.epoch_exists(0) {
            return None;
        }
        Some(last_true(0, self.index_limit_epoch(), |e| {
            self.epoch_exists(e)
        }))
    }

    /// The refusal of epoch `e`, which does not exist: it names the card's
    /// last valid epoch when it has one (errata E52 R2-34).
    pub(crate) fn epoch_gone(&self, e: u64) -> Error {
        match self.last_existing_epoch() {
            Some(last) => Error::EpochPastEnd { epoch: e, last },
            None => Error::EpochDoesNotExist(e),
        }
    }

    /// Member (e, s). Refuses a slot outside the table, an epoch ≥ 1 on a
    /// card with no epoch axis (spec §5 "No epoch axis": "every verb refuses
    /// one with no override"), an epoch that does not exist, and a slot whose
    /// row leaves no spending path ([`Evaluator::slot_refusal`]). An invalid
    /// member of an existing epoch is returned with `valid == false`
    /// (recovery verbs skip it and name it; hand-out verbs refuse it).
    pub fn member(&self, e: u64, s: usize) -> Result<Member, Error> {
        let slots = self.slot_count();
        if s >= slots {
            return Err(Error::SlotOutOfRange { slot: s, slots });
        }
        if !self.axis.has_axis() && e >= 1 {
            return Err(Error::NoEpochAxis(e));
        }
        if !self.epoch_exists(e) {
            return Err(self.epoch_gone(e));
        }
        // Spec §3 *Shapes*, §5: c = 2·(S_total·e + σ), σ = base_k + s.
        let chain = 2 * (self.chain_slots * e + self.chain_base + s as u64);
        debug_assert!(chain < MAX_CHAIN);
        let shape = match &self.shapes[s] {
            Ok(shape) => shape,
            // The written-form assertion, found once per slot, names the
            // member asked for (spec PR 40 (3); spec PR 41 (1): `member` and
            // `address` print the per-member line for the epoch asked for).
            Err(
                Error::WrittenFormInvalid { slot, reason, .. }
                | Error::WrittenFormInvalidSlot { slot, reason },
            ) => {
                return Err(Error::WrittenFormInvalid {
                    epoch: e,
                    slot: *slot,
                    reason: reason.clone(),
                });
            }
            Err(e) => return Err(e.clone()),
        };
        let values = Values {
            ev: self,
            e: e as i64,
        };
        let mut locks = Vec::new();
        // The written form has the checked form's locks, in the same order
        // (the lowering only moves an inserted lock within its site).
        collect_after_locks(shape.written(), &values, &mut locks);
        let valid = locks.iter().all(|l| l.in_range);
        let form = |t: &ENode| -> Result<(Option<Node>, String), Error> {
            Ok(if valid {
                (Some(to_md1(t, &values)?), render_plain(t, &values)?)
            } else {
                (None, render_display(t, &values))
            })
        };
        let (tree, script) = form(shape.written())?;
        let checked = match &shape.written {
            Some(_) => Some(form(&shape.tree)?),
            None => None,
        };
        Ok(Member {
            epoch: e,
            slot: s,
            chain: chain as u32,
            tree,
            script,
            checked,
            locks,
            valid,
            removed_units: shape.removed.clone(),
        })
    }

    /// Whether member (e, s) is valid (false when the epoch does not exist):
    /// `self.member(e, s).is_ok_and(|m| m.valid)`, read from the member's
    /// locks alone, with no tree or text built (review N-4 of the PR 39
    /// build: the epoch sweeps ask it at every step). [`Evaluator::member`]
    /// fails past its refusals only on a lock out of range, which is what
    /// makes a member invalid, so the two agree.
    pub fn member_valid(&self, e: u64, s: usize) -> bool {
        if s >= self.slot_count() || (!self.axis.has_axis() && e >= 1) || !self.epoch_exists(e) {
            return false;
        }
        let Ok(shape) = &self.shapes[s] else {
            return false;
        };
        let values = Values {
            ev: self,
            e: e as i64,
        };
        let mut locks = Vec::new();
        collect_after_locks(shape.written(), &values, &mut locks);
        locks.iter().all(|l| l.in_range)
    }

    /// Slot s's last valid epoch E_s: the largest e for which members (0, s)
    /// … (e, s) are all valid; `None` when (0, s) is invalid (spec §5). Every
    /// lock value is non-decreasing in e, so validity is monotone.
    pub fn last_valid_epoch(&self, s: usize) -> Option<u64> {
        let last = self.last_existing_epoch()?;
        if !self.member_valid(0, s) {
            return None;
        }
        Some(last_true(0, last, |e| self.member_valid(e, s)))
    }

    /// The set's last valid epoch: the largest E_s.
    pub fn set_last_valid_epoch(&self) -> Option<u64> {
        (0..self.slot_count())
            .filter_map(|s| self.last_valid_epoch(s))
            .max()
    }

    /// The first receivable epoch at `tip` (spec §5): the smallest e whose
    /// deadlines `D_k(e)`, for every kind the header carries whose `D_k(e)`
    /// is in range, are all at least the lead after the tip and not past (a
    /// height deadline must be above the tip, so the height lead counts at
    /// least one block; E90). 0 with no delta;
    /// `None` when no existing epoch qualifies; [`Error::TipLeadOverflow`]
    /// when the tip plus the lead overflows (errata E28).
    pub fn try_first_receivable_epoch(&self, tip: Tip, lead: Lead) -> Result<Option<u64>, Error> {
        if !self.axis.has_axis() {
            return Ok(Some(0));
        }
        let Some(last) = self.last_existing_epoch() else {
            return Ok(None);
        };
        let mut first = 0u64;
        for k in KINDS {
            let (Some(a), Some(d)) = (self.anchor[ki(k)], self.delta[ki(k)]) else {
                continue;
            };
            let (kind, at, lead) = match k {
                AbsKind::Height => ("height", tip.height, lead.blocks),
                AbsKind::Time => ("time", tip.time, lead.seconds),
            };
            // A height deadline must also be above the tip (E90).
            let raised = if k == AbsKind::Height {
                lead.max(1)
            } else {
                lead
            };
            let target = at.checked_add(raised).ok_or(Error::TipLeadOverflow {
                kind,
                tip: at,
                lead,
            })?;
            // Smallest e with A + e·Δ ≥ target (in i128: no overflow).
            let e_k = if a >= target {
                0
            } else {
                let (t, a, d) = (i128::from(target), i128::from(a), i128::from(d));
                u64::try_from((t - a + d - 1) / d).unwrap_or(u64::MAX)
            };
            // Past its range the kind drops out of the condition.
            let bound = if k.in_range(a) {
                let last_k = last_true(0, last, |e| k.in_range(a + e as i64 * d));
                e_k.min(last_k + 1)
            } else {
                0
            };
            first = first.max(bound);
        }
        Ok((first <= last).then_some(first))
    }

    /// The first receivable epoch, `None` also where
    /// [`Evaluator::try_first_receivable_epoch`] refuses the tip and lead.
    pub fn first_receivable_epoch(&self, tip: Tip, lead: Lead) -> Option<u64> {
        self.try_first_receivable_epoch(tip, lead).ok().flatten()
    }

    // ---- step 1: applying a row ------------------------------------------

    fn apply_row(&self, slot: usize, row: &Row) -> Result<Shape, Error> {
        let units = &self.walk.units;
        if row.0.len() != units.len() {
            return Err(Error::RowWidth {
                slot,
                got: row.0.len(),
                want: units.len(),
            });
        }
        for (u, op) in units.iter().zip(&row.0) {
            self.check_op(u, *op).map_err(|reason| Error::OpRefused {
                slot,
                unit: u.index,
                op: op.to_string(),
                reason,
            })?;
        }
        let mut tree = self.walk.root.clone();
        let mut ids = Ids(self.walk.next_id);
        // Every operation but off, in original unit order.
        for (u, op) in units.iter().zip(&row.0) {
            if !matches!(op, Op::Keep | Op::Off) {
                self.apply_op(&mut tree, &mut ids, u, *op)?;
            }
        }
        // Removals last, innermost first, on the tree as already rewritten.
        let removed: Vec<usize> = units
            .iter()
            .zip(&row.0)
            .filter(|(_, op)| **op == Op::Off)
            .map(|(u, _)| u.index)
            .collect();
        if !removed.is_empty() {
            let alt_ids: HashSet<u32> = removed
                .iter()
                .map(|&i| units[i].alt.expect("off only on branches").id())
                .collect();
            apply_removals(&mut tree, alt_ids, self.walk.ctx, &mut ids)?
                .ok_or(Error::NoSpendingPath { slot })?;
        }
        // Spec §5a "Cheapest form of an added lock": "A member whose checked
        // form passes is then **written**", last, after the removals; one
        // whose checked form fails keeps it (review M-1 of the PR 39 build),
        // so a recovery verb that meets it (a card of an earlier release)
        // reads the script that release funded. The written form
        // type-checks and is sane wherever the checked form is, which is
        // asserted here (r147 I-2).
        let w = (self.lowering)(&tree, self.walk.next_id, &mut ids);
        let written = if w != tree && checked_passes(&tree)? {
            check_written(slot, &w)?;
            Some(w)
        } else {
            None
        };
        Ok(Shape {
            tree,
            written,
            removed,
        })
    }

    /// The rules of an operation on a unit (spec §5a, §4 D): the structural
    /// ones ([`check_op_structure`]), then the deadline function a
    /// to-deadline or add-deadline needs.
    fn check_op(&self, u: &Unit, op: Op) -> Result<(), String> {
        check_op_structure(u, op)?;
        match op {
            Op::ToDeadline(_) => {
                for rk in &u.older_kinds {
                    let k = abs_of(*rk);
                    if !self.has_deadline_function(k) {
                        return Err(format!(
                            "to-deadline needs the {} deadline function (its delta and anchor)",
                            k.as_str()
                        ));
                    }
                }
                Ok(())
            }
            Op::AddDeadlineHeight(_) | Op::AddDeadlineTime(_) => {
                let k = if matches!(op, Op::AddDeadlineHeight(_)) {
                    AbsKind::Height
                } else {
                    AbsKind::Time
                };
                if !self.has_deadline_function(k) {
                    return Err(format!(
                        "{} needs the {} deadline function (its delta and anchor)",
                        op.name(),
                        k.as_str()
                    ));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn apply_op(&self, tree: &mut ENode, ids: &mut Ids, u: &Unit, op: Op) -> Result<(), Error> {
        let each = |tree: &mut ENode, f: &mut dyn FnMut(&mut ENode)| {
            for id in &u.lock_ids {
                let path = tree.path_to(*id).expect("unit lock in tree");
                f(tree.at_mut(&path));
            }
        };
        match op {
            Op::Keep | Op::Off => {}
            Op::Scale(k) => each(tree, &mut |n| {
                if let EBody::Lock(Lock::Older { value, .. }) = &mut n.body {
                    *value = scale(*value, k);
                }
            }),
            Op::SetWait(v) => each(tree, &mut |n| {
                if let EBody::Lock(Lock::Older { value, .. }) = &mut n.body {
                    *value = v as u16;
                }
            }),
            Op::Shift(j) => each(tree, &mut |n| {
                if let EBody::Lock(Lock::After {
                    val: AfterVal::Template { shift, .. },
                    ..
                }) = &mut n.body
                {
                    *shift = j;
                }
            }),
            Op::Open => each(tree, &mut |n| match &mut n.body {
                EBody::Lock(Lock::After { val, .. }) => *val = AfterVal::Open,
                EBody::Lock(Lock::Older { value, .. }) => *value = 1,
                _ => {}
            }),
            Op::ToWait(v) => each(tree, &mut |n| {
                if let EBody::Lock(Lock::After { kind, .. }) = n.body {
                    let rk = match kind {
                        AbsKind::Height => RelKind::Blocks,
                        AbsKind::Time => RelKind::Time,
                    };
                    n.tag = Tag::Older;
                    n.body = EBody::Lock(Lock::Older {
                        kind: rk,
                        value: v as u16,
                    });
                }
            }),
            Op::ToDeadline(j) => each(tree, &mut |n| {
                if let EBody::Lock(Lock::Older { kind, .. }) = n.body {
                    n.tag = Tag::After;
                    n.body = EBody::Lock(Lock::After {
                        kind: abs_of(kind),
                        val: AfterVal::Deadline { j },
                    });
                }
            }),
            Op::AddWait(v) => {
                let lock = Lock::Older {
                    kind: RelKind::Blocks,
                    value: v as u16,
                };
                insert_lock(tree, ids, u, lock, self.walk.ctx)?;
            }
            Op::AddDeadlineHeight(j) | Op::AddDeadlineTime(j) => {
                let kind = if matches!(op, Op::AddDeadlineHeight(_)) {
                    AbsKind::Height
                } else {
                    AbsKind::Time
                };
                let lock = Lock::After {
                    kind,
                    val: AfterVal::Deadline { j },
                };
                insert_lock(tree, ids, u, lock, self.walk.ctx)?;
            }
        }
        Ok(())
    }
}

/// The range of an operation's argument (spec §4 D: "scale k = 0 or |k| >
/// 15, a wait of 0 or above 65,535, shift j = 0 or |j| > 65,535, |j| > 65,535
/// for to-deadline and add-deadline"). Needs no template; the row codec
/// applies it as it reads.
pub fn check_op_argument(op: Op) -> Result<(), String> {
    let wait = |v: i64| (1..=65_535).contains(&v);
    let j_range = |j: i64| j.unsigned_abs() <= MAX_J as u64;
    match op {
        Op::Scale(k) if k == 0 || k.unsigned_abs() > 15 => {
            Err("scale takes k in −15…+15, k ≠ 0".into())
        }
        Op::SetWait(v) | Op::AddWait(v) | Op::ToWait(v) if !wait(v) => {
            Err(format!("{} takes a wait of 1…65,535", op.name()))
        }
        Op::Shift(j) if j == 0 || !j_range(j) => Err("shift takes j with 1 ≤ |j| ≤ 65,535".into()),
        Op::ToDeadline(j) | Op::AddDeadlineHeight(j) | Op::AddDeadlineTime(j) if !j_range(j) => {
            Err(format!("{} takes |j| ≤ 65,535", op.name()))
        }
        _ => Ok(()),
    }
}

/// The structural rules of an operation on a unit of the template as
/// written (spec §5a, §4 D), which need no header: keep always passes; a
/// constant `0`/`1` alternative and a script-less root unit take only keep;
/// the argument range ([`check_op_argument`]); `off` not on the root unit;
/// an operation whose target the unit lacks (scale, set-wait or to-deadline
/// with no `older()`; shift or to-wait with no `after()`; open with no lock;
/// add-wait with an `older()`; add-deadline with an `after()`); add-wait and
/// add-deadline only on a branch or a whole-script root unit, never on a
/// `sortedmulti`/`sortedmulti_a` unit; to-wait not on both `after()` kinds.
/// Returns the reason of the first rule broken, in that order.
pub fn check_op_structure(u: &Unit, op: Op) -> Result<(), String> {
    if op == Op::Keep {
        return Ok(());
    }
    if u.constant {
        return Err("a constant 0 or 1 alternative takes only keep".into());
    }
    if u.kind == UnitKind::RootScriptless {
        return Err("a script-less root unit takes only keep".into());
    }
    check_op_argument(op)?;
    let has_older = !u.older_kinds.is_empty();
    let has_after = !u.after_kinds.is_empty();
    let is_root = matches!(u.kind, UnitKind::RootLocks | UnitKind::RootWholeScript);
    let adds = |what: &str| -> Result<(), String> {
        if u.kind == UnitKind::RootLocks {
            return Err(format!(
                "{what} is valid only on a branch or a root unit that is the whole script"
            ));
        }
        if u.sorted {
            return Err(format!(
                "{what} on a sortedmulti or sortedmulti_a unit is refused (use multi or multi_a in a fixed key order)"
            ));
        }
        Ok(())
    };
    match op {
        Op::Keep => Ok(()),
        Op::Off if is_root => Err("off is not valid on the root unit".into()),
        Op::Off => Ok(()),
        Op::Scale(_) | Op::SetWait(_) if !has_older => {
            Err(format!("{} on a unit with no older()", op.name()))
        }
        Op::Scale(_) | Op::SetWait(_) => Ok(()),
        Op::AddWait(_) => {
            adds("add-wait")?;
            if has_older {
                Err("add-wait on a unit that has an older()".into())
            } else {
                Ok(())
            }
        }
        Op::Shift(_) if !has_after => Err("shift on a unit with no after()".into()),
        Op::Shift(_) => Ok(()),
        Op::Open if !u.has_lock() => Err("open on a unit with no lock".into()),
        Op::Open => Ok(()),
        Op::ToWait(_) if !has_after => Err("to-wait on a unit with no after()".into()),
        Op::ToWait(_) => {
            let h = u.after_kinds.contains(&AbsKind::Height);
            let t = u.after_kinds.contains(&AbsKind::Time);
            if h && t {
                Err("to-wait on a unit whose after()s are of both kinds".into())
            } else {
                Ok(())
            }
        }
        Op::ToDeadline(_) if !has_older => Err("to-deadline on a unit with no older()".into()),
        Op::ToDeadline(_) => Ok(()),
        Op::AddDeadlineHeight(_) | Op::AddDeadlineTime(_) => {
            adds(op.name())?;
            if has_after {
                return Err(format!("{} on a unit that has an after()", op.name()));
            }
            Ok(())
        }
    }
}

fn abs_of(k: RelKind) -> AbsKind {
    match k {
        RelKind::Blocks => AbsKind::Height,
        RelKind::Time => AbsKind::Time,
    }
}

/// `min(65535, max(1, ⌊v · 2ᵏ⌋))` (spec §5a scale).
pub fn scale(v: u16, k: i64) -> u16 {
    let v = u64::from(v);
    let r = if k >= 0 {
        v << k.min(16)
    } else {
        v >> (-k).min(16)
    };
    r.clamp(1, 65_535) as u16
}

/// The largest x in `lo..=hi` with `p(x)`, given `p(lo)` and p monotone
/// (true then false).
fn last_true(lo: u64, hi: u64, p: impl Fn(u64) -> bool) -> u64 {
    let (mut lo, mut hi) = (lo, hi);
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        if p(mid) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// Evaluation step 2 at epoch e.
struct Values<'a> {
    ev: &'a Evaluator,
    e: i64,
}

impl LockValues for Values<'_> {
    fn after_value(&self, kind: AbsKind, val: AfterVal) -> i64 {
        let delta = self.ev.delta[ki(kind)].unwrap_or(0);
        match val {
            AfterVal::Template { h, shift } => i64::from(h) + (self.e + shift) * delta,
            AfterVal::Deadline { j } => {
                self.ev.anchor[ki(kind)].unwrap_or(kind.minimum()) + (self.e + j) * delta
            }
            AfterVal::Open => kind.minimum(),
        }
    }
}

fn collect_after_locks(n: &ENode, values: &dyn LockValues, out: &mut Vec<MemberLock>) {
    if let EBody::Lock(Lock::After { kind, val }) = n.body {
        let unclamped = values.after_value(kind, val);
        let value = unclamped.max(kind.minimum());
        out.push(MemberLock {
            kind,
            unclamped,
            value,
            clamped: unclamped < kind.minimum(),
            in_range: kind.in_range(value),
            open: matches!(val, AfterVal::Open),
        });
    }
    for c in n.children() {
        collect_after_locks(c, values, out);
    }
}

// ---- add-wait and add-deadline rewrites (spec §5a) -------------------------

fn lock_node(ids: &mut Ids, lock: Lock) -> ENode {
    let tag = match lock {
        Lock::After { .. } => Tag::After,
        Lock::Older { .. } => Tag::Older,
    };
    ENode::new(ids.fresh(), tag, EBody::Lock(lock))
}

/// `v:L`.
fn v_lock(ids: &mut Ids, lock: Lock) -> ENode {
    let l = lock_node(ids, lock);
    ENode::wrap(ids.fresh(), Tag::Verify, l)
}

/// `and_v(v:L,1)`, written `tv:L`.
fn t_v_lock(ids: &mut Ids, lock: Lock) -> ENode {
    let v = v_lock(ids, lock);
    let one = ENode::new(ids.fresh(), Tag::True, EBody::Empty);
    ENode::new(ids.fresh(), Tag::AndV, EBody::Children(vec![v, one]))
}

fn take(n: &mut ENode) -> ENode {
    std::mem::replace(n, ENode::new(u32::MAX, Tag::False, EBody::Empty))
}

/// The and_v form: `and_v(v:L,X)`, the insertion point descending through
/// `n:` and `v:` wrappers only (spec §5a).
fn and_v_form(target: &mut ENode, ids: &mut Ids, lock: Lock) {
    let mut p = target;
    while matches!(p.tag, Tag::ZeroNotEqual | Tag::Verify) {
        p = &mut p.children_mut()[0];
    }
    let x = take(p);
    let v = v_lock(ids, lock);
    *p = ENode::new(ids.fresh(), Tag::AndV, EBody::Children(vec![v, x]));
}

/// The and_n form: `andor(X,and_v(v:L,1),0)`, written `and_n(X,tv:L)` (a
/// checked form, spec §5a; [`crate::lower`] writes the member).
fn and_n_form(target: &mut ENode, ids: &mut Ids, lock: Lock) {
    let x = take(target);
    let y = t_v_lock(ids, lock);
    let zero = ENode::new(ids.fresh(), Tag::False, EBody::Empty);
    *target = ENode::new(ids.fresh(), Tag::AndOr, EBody::Children(vec![x, y, zero]));
}

/// Inserts `lock` into unit `u` by the rewrite its position and type choose
/// (spec §5a "Adding a wait", "Adding a deadline").
fn insert_lock(
    tree: &mut ENode,
    ids: &mut Ids,
    u: &Unit,
    lock: Lock,
    ctx: ScriptCtx,
) -> Result<(), Error> {
    match (u.kind, u.alt) {
        (UnitKind::Branch, Some(alt)) => {
            let split_id = u.split.expect("branch has a split");
            let split_path = tree.path_to(split_id).expect("split in tree");
            let split = tree.at_mut(&split_path);
            match alt {
                Alt::Node(id) if split.tag == Tag::OrD && split.children()[0].id == id => {
                    // X of or_d(X,Z) → andor(X,tv:L,Z), a checked form.
                    let mut kids = match take_children(split) {
                        k if k.len() == 2 => k,
                        _ => unreachable!("or_d has two children"),
                    };
                    let z = kids.pop().expect("z");
                    let x = kids.pop().expect("x");
                    let y = t_v_lock(ids, lock);
                    split.tag = Tag::AndOr;
                    split.body = EBody::Children(vec![x, y, z]);
                }
                Alt::Node(id) if split.tag == Tag::OrC && split.children()[0].id == id => {
                    // X of or_c(X,Z) → andor(X,v:L,Z).
                    let mut kids = take_children(split);
                    let z = kids.pop().expect("z");
                    let x = kids.pop().expect("x");
                    let y = v_lock(ids, lock);
                    split.tag = Tag::AndOr;
                    split.body = EBody::Children(vec![x, y, z]);
                }
                Alt::Pair { y, .. } => {
                    // The (X, Y) pair of an andor: Y → and_v(v:L,Y).
                    let p = tree.path_to(y).expect("pair y");
                    and_v_form(tree.at_mut(&p), ids, lock);
                }
                Alt::Node(id) => {
                    let mut p = tree.path_to(id).expect("alt node");
                    // or_b's second child: below the a:/s: wrapper or_b
                    // requires, which stays outside the rewrite.
                    let parent_is_or_b =
                        tree.at(&p[..p.len() - 1]).tag == Tag::OrB && p.last() == Some(&1);
                    if parent_is_or_b && matches!(tree.at(&p).tag, Tag::Alt | Tag::Swap) {
                        p.push(0);
                    }
                    typed_insert(tree.at_mut(&p), ids, lock, ctx)?;
                }
            }
        }
        (UnitKind::RootWholeScript, _) => {
            let id = u.node.expect("whole-script root has a node");
            let p = tree.path_to(id).expect("script root");
            typed_insert(tree.at_mut(&p), ids, lock, ctx)?;
        }
        _ => unreachable!("check_op refuses add-wait/add-deadline here"),
    }
    Ok(())
}

fn take_children(n: &mut ENode) -> Vec<ENode> {
    match std::mem::replace(&mut n.body, EBody::Empty) {
        EBody::Children(c) => c,
        _ => unreachable!("a split has children"),
    }
}

/// A unit X that is B, u and e takes the and_n form; every other unit the
/// and_v form (spec §5a: "decided by the unit's own type, never by a list of
/// positions").
fn typed_insert(
    target: &mut ENode,
    ids: &mut Ids,
    lock: Lock,
    ctx: ScriptCtx,
) -> Result<(), Error> {
    let t = type_of(target, ctx)?;
    if t.b && t.u && t.e {
        and_n_form(target, ids, lock);
    } else {
        and_v_form(target, ids, lock);
    }
    Ok(())
}

// ---- removals (spec §5a "Removing a branch") -------------------------------

fn post_order_splits(n: &ENode, out: &mut Vec<u32>) {
    for c in n.children() {
        post_order_splits(c, out);
    }
    if crate::tree::is_split(n.tag) || (n.tag == Tag::Tr && !n.children().is_empty()) {
        out.push(n.id);
    }
}

/// Removes the alternatives whose ids are in `removed`, innermost first.
/// `Ok(None)` when the row leaves no spending path; an error when a
/// surviving `andor` pair's Y does not type.
fn apply_removals(
    tree: &mut ENode,
    mut removed: HashSet<u32>,
    ctx: ScriptCtx,
    ids: &mut Ids,
) -> Result<Option<()>, Error> {
    let mut order = Vec::new();
    post_order_splits(tree, &mut order);
    for sid in order {
        let Some(path) = tree.path_to(sid) else {
            continue;
        };
        let node = tree.at(&path);
        if node.tag == Tag::Tr {
            let EBody::Tr { tree: Some(t), .. } = &node.body else {
                continue;
            };
            let mut leaves = Vec::new();
            crate::walk::flatten_taptree(t, &mut leaves);
            if !leaves.iter().any(|l| removed.contains(&l.id)) {
                continue;
            }
            // A removed leaf's sibling subtree moves up one level; removing
            // every leaf leaves a key-path-only tr().
            let pruned = prune_taptree(t, &removed);
            if let EBody::Tr { tree: slot, .. } = &mut tree.at_mut(&path).body {
                *slot = pruned.map(Box::new);
            }
            continue;
        }
        let alts = alternatives(node);
        let marked: Vec<bool> = alts.iter().map(|a| removed.contains(&a.id())).collect();
        if !marked.iter().any(|m| *m) {
            continue;
        }
        // A constant 0 alternative counts as already removed.
        let gone: Vec<bool> = alts
            .iter()
            .zip(&marked)
            .map(|(a, m)| {
                *m || matches!(a, Alt::Node(id) if node.find(*id).is_some_and(|n| n.tag == Tag::False))
            })
            .collect();
        if gone.iter().all(|g| *g) {
            // No paths left: the nearest enclosing alternative is removed too.
            let Some(enclosing) = enclosing_alternative(tree, &path) else {
                return Ok(None);
            };
            removed.insert(enclosing);
            continue;
        }
        let survivor = gone.iter().position(|g| !*g).expect("a survivor");
        let replacement = survivor_node(node, survivor, ctx, ids)?;
        *tree.at_mut(&path) = replacement;
    }
    Ok(Some(()))
}

/// The id of the alternative (of the nearest enclosing split, an `andor`
/// pair, or a tap leaf) that contains the node at `path`.
fn enclosing_alternative(tree: &ENode, path: &[usize]) -> Option<u32> {
    for k in (0..path.len()).rev() {
        let anc = tree.at(&path[..k]);
        if anc.tag == Tag::Tr {
            // Descend through TapTree nodes to the leaf.
            let mut n = &anc.children()[path[k]];
            let mut i = k + 1;
            while n.tag == Tag::TapTree {
                n = &n.children()[path[i]];
                i += 1;
            }
            return Some(n.id);
        }
        if crate::tree::is_split(anc.tag) {
            let child = path[k];
            if anc.tag == Tag::AndOr && child < 2 {
                return Some(anc.children()[0].id);
            }
            return Some(anc.children()[child].id);
        }
    }
    None
}

fn prune_taptree(n: &ENode, removed: &HashSet<u32>) -> Option<ENode> {
    if n.tag == Tag::TapTree {
        let l = prune_taptree(&n.children()[0], removed);
        let r = prune_taptree(&n.children()[1], removed);
        match (l, r) {
            (Some(l), Some(r)) => Some(ENode::new(n.id, Tag::TapTree, EBody::Children(vec![l, r]))),
            (Some(x), None) | (None, Some(x)) => Some(x),
            (None, None) => None,
        }
    } else if removed.contains(&n.id) {
        None
    } else {
        Some(n.clone())
    }
}

/// The split replaced by its surviving alternative, restoring the split's own
/// type (spec §5a removal table).
fn survivor_node(
    split: &ENode,
    survivor: usize,
    ctx: ScriptCtx,
    ids: &mut Ids,
) -> Result<ENode, Error> {
    let c = split.children();
    Ok(match split.tag {
        // or_b, or_d, or_i: the survivor stands alone; an a:/s: wrapper that
        // or_b required on its second child is dropped.
        Tag::OrB if survivor == 1 && matches!(c[1].tag, Tag::Alt | Tag::Swap) => {
            c[1].children()[0].clone()
        }
        Tag::OrB | Tag::OrD | Tag::OrI => c[survivor].clone(),
        // or_c(X,Z): a surviving X becomes v:X; a surviving Z stands alone.
        Tag::OrC if survivor == 0 => ENode::wrap(ids.fresh(), Tag::Verify, c[0].clone()),
        Tag::OrC => c[1].clone(),
        // andor(X,Y,Z): a surviving Z stands alone; a surviving pair becomes
        // andor(X,Y,0) when Y is B-typed, and and_v(v:X,Y) otherwise.
        Tag::AndOr if survivor == 1 => c[2].clone(),
        Tag::AndOr => {
            // A Y that does not type is refused, never given a form by
            // default.
            let y_is_b = type_of(&c[1], ctx)?.b;
            if y_is_b {
                let zero = ENode::new(ids.fresh(), Tag::False, EBody::Empty);
                ENode::new(
                    split.id,
                    Tag::AndOr,
                    EBody::Children(vec![c[0].clone(), c[1].clone(), zero]),
                )
            } else {
                let vx = ENode::wrap(ids.fresh(), Tag::Verify, c[0].clone());
                ENode::new(
                    ids.fresh(),
                    Tag::AndV,
                    EBody::Children(vec![vx, c[1].clone()]),
                )
            }
        }
        _ => unreachable!("not a split"),
    })
}

/// Whether a checked form type-checks and is sane (spec §5a "Cheapest form
/// of an added lock": only "a member whose checked form passes is then
/// **written**"), judged once per slot with every `after()` at its kind's
/// minimum: types and sanity, the script limits aside, do not depend on
/// lock values, so the verdict holds at every valid epoch of the slot (spec
/// PR 41 (2)). The script limits, which grow with the epoch, are judged at
/// E_s by the row check (`guard::row_check`), not here; at the minimum
/// values this check sees the smallest script, so a checked form within
/// the limits here but over them at E_s is still written (lowered), and the
/// row check refuses it at `create` (review m-4 of the spec PR 40 build: a
/// corner only a card of another release can reach).
fn checked_passes(checked: &ENode) -> Result<bool, Error> {
    let c = member_analysis(&to_md1(checked, &crate::tree::TypingValues)?);
    Ok(c.passes())
}

/// Spec §5a (r147 I-2, r148 M-4): a written form that fails to type-check
/// or is not sane where its checked form passes is an implementation error,
/// [`Error::WrittenFormInvalidSlot`] — never a refusal of the row and never
/// a fallback to the checked form. Judged once per slot, as
/// [`checked_passes`] judges, so every valid member of the slot fails
/// alike: the error names the slot (spec PR 41 (1)), and
/// [`Evaluator::member`] names the member asked for.
fn check_written(slot: usize, written: &ENode) -> Result<(), Error> {
    let w = member_analysis(&to_md1(written, &crate::tree::TypingValues)?);
    match w.type_error.or(w.size_error).or(w.sanity_error) {
        None => Ok(()),
        Some(reason) => Err(Error::WrittenFormInvalidSlot { slot, reason }),
    }
}

/// What rust-miniscript says of a member script: the type check, the sanity
/// check (non-malleable, signature on every path, no timelock mixing,
/// resource limits, no repeated keys) and whether its absolute or relative
/// locks mix kinds on a path. Informational (the row check that refuses on it
/// is M9's, spec §5a "Rows must yield valid members (P)").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberAnalysis {
    /// `None` when the member type-checks, else rust-miniscript's error.
    /// A script over the P2WSH size limit, which rust-miniscript refuses
    /// as it parses, is not a type error: it is [`MemberAnalysis::size_error`]
    /// (spec PR 44 (2): "a script over the size limit named as such, never
    /// \"not well-typed\"", review r171 M-4).
    pub type_error: Option<String>,
    /// `None` unless the member's script is over the size limit
    /// rust-miniscript enforces as it parses (a P2WSH script over 3,600
    /// bytes, the standardness limit, or over 10,000, the consensus one; a
    /// bare `sh()` body over 520 bytes, the consensus limit, spec PR 48
    /// (2)), else rust-miniscript's error. Set only where `type_error` is
    /// `None`.
    pub size_error: Option<String>,
    /// Which limit [`MemberAnalysis::size_error`] names: a P2WSH witness
    /// script's (3,600 bytes, standard; 10,000, consensus) or a bare `sh()`
    /// body's redeem script's (520 bytes, `MAX_SCRIPT_ELEMENT_SIZE`,
    /// consensus; spec PR 48 (2)). `None` exactly when `size_error` is.
    pub size_kind: Option<ScriptSize>,
    /// `None` when the member passes `sanity_check()`, else the error.
    pub sanity_error: Option<String>,
}

/// The script whose size limit a member passes (spec §5a; spec PR 48 (2)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptSize {
    /// A P2WSH witness script (`wsh()`, `sh(wsh())`): over 3,600 bytes is
    /// not standard (`MAX_STANDARD_P2WSH_SCRIPT_SIZE`).
    P2wsh,
    /// A bare `sh()` body's redeem script: over 520 bytes no spend may push
    /// (`MAX_SCRIPT_ELEMENT_SIZE`, consensus).
    P2sh,
}

impl MemberAnalysis {
    /// Whether the member type-checks, is within the size limit and is sane.
    pub fn passes(&self) -> bool {
        self.type_error.is_none() && self.size_error.is_none() && self.sanity_error.is_none()
    }
}

/// Which script size limit a rust-miniscript parse error is
/// ([`MemberAnalysis::size_error`]), if it is one: its `ScriptContextError`
/// `MaxWitnessScriptSizeExceeded` (a P2WSH witness script) or
/// `MaxRedeemScriptSizeExceeded` (a bare `sh()` body's redeem script over
/// 520 bytes, spec PR 48 (2)), a type rust-miniscript does not export, so
/// each is told by its variant's name.
///
/// Coupling (review pr44 r1 M-3): this holds for the vendored
/// rust-miniscript `vendor/miniscript` at rev `ff4732e`, where
/// `ScriptContextError` derives `Debug` and both variants are raised at
/// parse time by `check_global_validity` (`Segwitv0` and `Legacy`). A bump
/// that renames or nests a variant would send the size case back to
/// `type_error` ("not well-typed", which spec §5a forbids). The guards are
/// the rows `pr44_size_is_its_own_cause` (a real 3,601+ byte member must
/// give `size_error`) and `pr48_p2sh_size_is_its_own_cause` (a real 521-byte
/// bare `sh()` body): re-run them on every `ci/repro/vendor-freshness.sh`
/// bump.
fn size_error_kind(err: &miniscript::Error) -> Option<ScriptSize> {
    match err {
        miniscript::Error::ContextError(e) => {
            let name = format!("{e:?}");
            if name.starts_with("MaxWitnessScriptSizeExceeded") {
                Some(ScriptSize::P2wsh)
            } else if name.starts_with("MaxRedeemScriptSizeExceeded") {
                Some(ScriptSize::P2sh)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Analyses a member's md1 tree with rust-miniscript, keys replaced by
/// synthetic names (typing and sanity do not depend on the key values).
pub fn member_analysis(tree: &Node) -> MemberAnalysis {
    use miniscript::Descriptor as MsDescriptor;
    let mut ids = Ids(0);
    let Ok(e) = crate::tree::from_md1(tree, &mut ids) else {
        return MemberAnalysis {
            type_error: Some("not an md1 tree the evaluator reads".into()),
            size_error: None,
            size_kind: None,
            sanity_error: None,
        };
    };
    let text = match crate::tree::typing_text_valued(&e) {
        Ok(t) => t,
        Err(err) => {
            return MemberAnalysis {
                type_error: Some(err.to_string()),
                size_error: None,
                size_kind: None,
                sanity_error: None,
            };
        }
    };
    match MsDescriptor::<String>::from_str(&text) {
        Err(err) if size_error_kind(&err).is_some() => MemberAnalysis {
            type_error: None,
            size_kind: size_error_kind(&err),
            size_error: Some(err.to_string()),
            sanity_error: None,
        },
        Err(err) => MemberAnalysis {
            type_error: Some(err.to_string()),
            size_error: None,
            size_kind: None,
            sanity_error: None,
        },
        Ok(d) => MemberAnalysis {
            type_error: None,
            size_error: None,
            size_kind: None,
            sanity_error: d.sanity_check().err().map(|e| e.to_string()),
        },
    }
}

/// The units a template has, for callers that only need the walk.
pub fn units(template: &Descriptor) -> Result<Vec<Unit>, Error> {
    Ok(unit_walk(template)?.units)
}

/// Whether an md1 tree is a bare `sh()` whose body is not a plain `pk`,
/// `pkh`, `multi` or `sortedmulti` (spec §5a *A bare `sh()` holds only what
/// Core parses there*, build readings of PRs 48 and 49, item 10): Bitcoin
/// Core parses only those, `wpkh` and `wsh` inside `sh()`, so `scantxoutset`
/// cannot scan any other body. The nested segwit forms are not bare.
pub fn bare_sh_refused(tree: &Node) -> bool {
    use md_codec::tree::Body;
    let kids = |n: &Node| -> Vec<Tag> {
        match &n.body {
            Body::Children(c) | Body::Variable { children: c, .. } => {
                c.iter().map(|x| x.tag).collect()
            }
            _ => Vec::new(),
        }
    };
    let body = match &tree.body {
        Body::Children(c) if tree.tag == Tag::Sh && c.len() == 1 => &c[0],
        _ => return false,
    };
    !bare_sh_body_plain(body.tag, &kids(body))
}

/// [`bare_sh_refused`] on a working tree (an [`ENode`] of the evaluator,
/// its locks unvalued): the same rule, judged on the same tags.
pub(crate) fn bare_sh_refused_working(tree: &ENode) -> bool {
    match tree.children() {
        [body] if tree.tag == Tag::Sh => {
            let kids: Vec<Tag> = body.children().iter().map(|x| x.tag).collect();
            !bare_sh_body_plain(body.tag, &kids)
        }
        _ => false,
    }
}

/// Whether a working tree is a bare `sh()`: an `sh()` whose body is neither
/// `wsh()` nor `wpkh()` (spec §5a).
pub(crate) fn is_bare_sh_working(tree: &ENode) -> bool {
    tree.tag == Tag::Sh
        && !matches!(
            tree.children().first().map(|b| b.tag),
            Some(Tag::Wsh | Tag::Wpkh)
        )
}

/// Whether a bare `sh()` body of tag `tag`, its children's tags `kids`, is
/// one Bitcoin Core parses there: the nested segwit forms, a `multi` or
/// `sortedmulti` (a key list), and `pk` and `pkh` (md1 carries a body's
/// `pk` and `pkh` as `pk_k` and `pk_h`, its `c:` implied; `c:pk_k` and
/// `c:pk_h` read the same). A lock anywhere makes it
/// miniscript, which no such shape holds.
fn bare_sh_body_plain(tag: Tag, kids: &[Tag]) -> bool {
    match tag {
        Tag::Wsh | Tag::Wpkh | Tag::Multi | Tag::SortedMulti | Tag::Pkh | Tag::PkK | Tag::PkH => {
            true
        }
        Tag::Check => matches!(kids, [Tag::PkK] | [Tag::PkH]),
        _ => false,
    }
}
