//! Text descriptions of a template's units and of a card's slot table, for
//! `mr units` and `mr decode` (spec §7 `units`, `decode`; §5a; §7a "Track
//! deadlines by hand"). *Default* wording except where the spec quotes it.
//!
//! Every printed number follows the thousands-separator rule: separators in
//! prose numbers, never in script text (`after(1312560)`), unit and slot
//! indexes, epochs, or ids.

use std::collections::BTreeSet;

use md_codec::Descriptor;
use md_codec::tree::InternalKey;

use crate::Error;
use crate::eval::{EpochAxis, Evaluator, Lowering, Op, Row, Tip, check_op_structure};
use crate::guard;
use crate::header::{Header, OwnMark, SeatMap, letter_char};
use crate::hot::{blocks_wait_text, days_text};
use crate::paths::{LockKind, LockOrigin, PathLock};
use crate::tip::{self, fmt_int};
use crate::tree::{AsWritten, Lock, RelKind, render_display};
use crate::walk::{Alt, Unit, UnitKind, Walk, tr_internal_key};

/// Spec §5a "Taproot key path": printed once by `mr units` for a `tr()`
/// template whose internal key is spendable.
pub const TR_KEY_PATH_NOTICE: &str = "the internal key can spend every member of this set at once, whatever the locks; this row constrains only the script paths";

/// Whether the template is a `tr()` with a spendable internal key.
pub fn internal_key_spendable(template: &Descriptor) -> bool {
    matches!(tr_internal_key(template), Some(InternalKey::Slot(_)))
}

/// The template as written, `@i` keys (stored numbering).
pub fn template_text(walk: &Walk) -> String {
    render_display(&walk.root, &AsWritten)
}

/// Spec §5a "No bare `0` or `1` in any text `mr` writes" (§9 Q46, spec PR
/// 40 (1)): `create` and `upgrade` warn on stderr on a template constant that
/// stays bare in the text `mr` prints (one not written `t:`, `l:`, `u:` or
/// `and_n`), "template has a bare 0 or 1 at unit &lt;n&gt;: Coldcard's parser
/// refuses it", once for each such constant, in the template's pre-order,
/// with &lt;n&gt; the `mr units` number of the branch whose subtree holds it, or
/// of the whole-script root unit of a template with no branch; a constant
/// inside no branch of a template with branches, whether or not it has a
/// root unit, "template has a bare 0 or 1 outside every branch: Coldcard's
/// parser refuses it". A template with no miniscript has no constant. The
/// texts are the spec's, without the "warning: " the CLI's report adds;
/// two constants in one unit give two equal lines.
pub fn bare_constant_warnings(walk: &Walk) -> Vec<String> {
    let within = |id: u32, node: u32| walk.root.find(node).is_some_and(|n| n.find(id).is_some());
    let branchless = walk.units.iter().all(|u| u.kind != UnitKind::Branch);
    crate::tree::bare_constants(&walk.root)
        .into_iter()
        .map(|id| {
            let unit = walk.units.iter().find(|u| match (u.kind, u.alt) {
                (UnitKind::Branch, Some(Alt::Node(n))) => within(id, n),
                (UnitKind::Branch, Some(Alt::Pair { x, y })) => within(id, x) || within(id, y),
                (UnitKind::RootWholeScript, _) => {
                    branchless && u.node.is_some_and(|n| within(id, n))
                }
                _ => false,
            });
            match unit {
                Some(u) => format!(
                    "template has a bare 0 or 1 at unit {}: Coldcard's parser refuses it",
                    u.index
                ),
                None => "template has a bare 0 or 1 outside every branch: Coldcard's parser \
                         refuses it"
                    .to_owned(),
            }
        })
        .collect()
}

/// An operation in words (spec §7 `decode`: "its operation on each unit in
/// words").
pub fn op_words(op: Op) -> String {
    let epochs = |j: i64| {
        let n = j.unsigned_abs();
        let sign = if j > 0 { "+" } else { "-" };
        format!("{sign}{n} epoch{}", if n == 1 { "" } else { "s" })
    };
    match op {
        Op::Keep => "unchanged".into(),
        Op::Off => "this branch is removed".into(),
        Op::Scale(k) => match k {
            1 => "every older() is doubled".into(),
            -1 => "every older() is halved".into(),
            k if k > 0 => format!("every older() is multiplied by 2^{k}"),
            k => format!("every older() is divided by 2^{}", -k),
        },
        Op::SetWait(v) => format!("every older() is set to {}", fmt_int(i128::from(v))),
        Op::AddWait(v) => format!("adds older({v})"),
        Op::Shift(j) => format!("every after() moves {}", epochs(j)),
        Op::Open => "every lock at its kind's minimum".into(),
        Op::ToWait(v) => format!("every after() becomes older({v})"),
        Op::ToDeadline(j) => format!(
            "every older() becomes an after() at the deadline of epoch e{}",
            signed(j)
        ),
        Op::AddDeadlineHeight(j) => {
            format!(
                "adds a height after() at the deadline of epoch e{}",
                signed(j)
            )
        }
        Op::AddDeadlineTime(j) => {
            format!(
                "adds a time after() at the deadline of epoch e{}",
                signed(j)
            )
        }
    }
}

fn signed(j: i64) -> String {
    match j {
        0 => String::new(),
        j if j > 0 => format!(" + {j}"),
        j => format!(" - {}", -j),
    }
}

/// Whether an operation is available on a unit (spec §7 `units`: "whether
/// `off`, add-wait and add-deadline are available there"; §5a: "`mr units`
/// and `decode` mark each unit where `off`, add-wait or add-deadline would be
/// refused").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpMark {
    /// The operation passes the structural rules and the member row check.
    Available,
    /// A structural rule refuses it (the reason).
    Unavailable(String),
    /// It passes the structural rules, but the member it makes fails the
    /// member row check (the reason).
    RowCheck(String),
    /// Its probe meets the written-form assertion (spec §5a "Cheapest form
    /// of an added lock"): an implementation error, never a refusal of the
    /// row (review M-2 of the PR 39 build), marked [`INTERNAL_ERROR_MARK`],
    /// the slot and epoch left out (spec PR 41 (4)).
    InternalError(String),
}

impl OpMark {
    /// The mark as text: `available`, `unavailable (<reason>)`, `refused
    /// by the member row check (<reason>)` or the internal error's text.
    pub fn text(&self) -> String {
        match self {
            OpMark::Available => "available".into(),
            OpMark::Unavailable(r) => format!("unavailable ({r})"),
            OpMark::RowCheck(r) => format!("refused by the member row check ({r})"),
            OpMark::InternalError(r) => r.clone(),
        }
    }
}

/// The mark of a unit operation whose written form would fail as a row's
/// only operation (spec §5a, §7 `mr units`; spec PR 41 (4)): the member is
/// the template with that one operation, every other unit kept, each lock
/// at its kind's minimum.
pub const INTERNAL_ERROR_MARK: &str =
    "internal error (a bug): its written form fails its type or sanity check; please report it";

/// The operations `units` marks, each with the argument its probe uses.
pub const MARKED_OPS: [Op; 4] = [
    Op::Off,
    Op::AddWait(144),
    Op::AddDeadlineHeight(1),
    Op::AddDeadlineTime(1),
];

/// A synthetic axis with both deltas and both anchors, so a probe row is
/// never refused for a missing delta (the card's own axis decides nothing
/// structural here).
const PROBE_AXIS: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(31_536_000),
    anchor_height: Some(1_000_000),
    anchor_time: Some(1_900_000_000),
};

/// The mark of `op` on unit `u` of `template`: the structural rules
/// ([`check_op_structure`]), then the member row check of a one-row card
/// with `op` on the unit and keep elsewhere, at epoch 0.
pub fn op_mark(template: &Descriptor, units: &[Unit], u: usize, op: Op) -> OpMark {
    op_mark_lowered(template, units, u, op, crate::lower::lower_member)
}

/// [`op_mark`] with another [`Lowering`]: a test hook for the written-form
/// assertion's mark (spec §5a, r147 I-2; review M-2 of the spec PR 39
/// build), which no verb calls.
#[doc(hidden)]
pub fn op_mark_lowered(
    template: &Descriptor,
    units: &[Unit],
    u: usize,
    op: Op,
    lowering: Lowering,
) -> OpMark {
    if let Err(r) = check_op_structure(&units[u], op) {
        return OpMark::Unavailable(r);
    }
    let mut row = Row::identity(units.len());
    row.0[u] = op;
    let ev = match crate::walk::unit_walk(template)
        .and_then(|walk| Evaluator::from_walk_lowered(walk, PROBE_AXIS, vec![row], true, lowering))
    {
        Ok(ev) => ev,
        Err(e) => return row_check_mark(e),
    };
    match guard::row_check(&ev, 1, &[0]) {
        Ok(()) => OpMark::Available,
        Err(e) => row_check_mark(e),
    }
}

fn row_check_mark(e: Error) -> OpMark {
    match e {
        Error::WrittenFormInvalid { .. } | Error::WrittenFormInvalidSlot { .. } => {
            OpMark::InternalError(INTERNAL_ERROR_MARK.to_owned())
        }
        Error::RowCheck { reason, .. } => OpMark::RowCheck(reason),
        Error::NoSpendingPath { .. } => {
            OpMark::RowCheck("the member would have no spending path".into())
        }
        Error::RowCreatesMix { .. } => OpMark::RowCheck(
            "a path would mix a height and a time lock, or a block and a time wait".into(),
        ),
        // A mark has no "slot <s>, epoch <e>: " head (review pr44 r1 N-1);
        // it tells the two sizes apart (spec PR 48 (12)).
        Error::RowScriptSize { .. } => OpMark::RowCheck(
            "its P2WSH script would be over 3,600 bytes, which is not standard".into(),
        ),
        // First among the causes (spec §5a, review r212 N-5): every
        // operation that adds a lock to a bare `sh()` body meets it.
        Error::BareShBody { .. } => OpMark::RowCheck(
            "its bare `sh()` body would not be a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core could not scan it".into(),
        ),
        Error::RowScriptSizeP2sh { .. } => OpMark::RowCheck(
            "its P2SH script would be over 520 bytes, the most a spend may push".into(),
        ),
        other => OpMark::RowCheck(other.to_string()),
    }
}

fn keys_text(keys: &[u8]) -> String {
    if keys.is_empty() {
        return "no key".into();
    }
    let v: Vec<String> = keys.iter().map(|k| format!("@{k}")).collect();
    format!("keys {}", v.join(", "))
}

/// The keys a unit holds, in first-appearance order.
fn unit_keys(walk: &Walk, u: &Unit) -> Vec<u8> {
    let mut keys = Vec::new();
    let mut add = |id: u32| {
        if let Some(n) = walk.root.find(id) {
            n.key_order(&mut keys);
        }
    };
    match u.kind {
        UnitKind::Branch => match u.alt {
            Some(Alt::Node(id)) => add(id),
            Some(Alt::Pair { x, y }) => {
                add(x);
                add(y);
            }
            None => {}
        },
        UnitKind::RootWholeScript => {
            if let Some(id) = u.node {
                add(id);
            }
        }
        UnitKind::RootScriptless => walk.root.key_order(&mut keys),
        UnitKind::RootLocks => {}
    }
    keys
}

fn unit_locks(walk: &Walk, u: &Unit) -> String {
    let locks: Vec<String> = u
        .lock_ids
        .iter()
        .filter_map(|id| walk.root.find(*id))
        .map(|n| render_display(n, &AsWritten))
        .collect();
    if locks.is_empty() {
        "no lock".into()
    } else {
        format!("locks {}", locks.join(", "))
    }
}

/// The unit listing (spec §7 `units`): each unit's kind, text, keys and
/// locks, then the mark of `off`, add-wait and add-deadline there (a
/// script-less root unit and a constant alternative take only keep).
pub fn unit_lines(template: &Descriptor, walk: &Walk) -> Vec<String> {
    unit_lines_numbered(template, walk, None)
}

/// `s` with each `@i` in the stored numbering written as its typed `@j`
/// (`stored_to_typed`).
fn typed_text(s: &str, stored_to_typed: &std::collections::BTreeMap<u8, u32>) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c != '@' {
            continue;
        }
        let mut d = String::new();
        while let Some(&n) = chars.peek().filter(|n| n.is_ascii_digit()) {
            d.push(n);
            chars.next();
        }
        match d.parse::<u8>().ok().and_then(|i| stored_to_typed.get(&i)) {
            Some(j) => out.push_str(&j.to_string()),
            None => out.push_str(&d),
        }
    }
    out
}

/// [`unit_lines`], each unit whose keys the typed numbering moves labelled
/// in both numberings when `stored_to_typed` is given: "`…` (typed `…`);
/// keys @3 (typed @4)" (journeys r7 R7-17: read as typed numbers, the
/// stored ones led back into the R6-2 swap).
pub fn unit_lines_numbered(
    template: &Descriptor,
    walk: &Walk,
    stored_to_typed: Option<&std::collections::BTreeMap<u8, u32>>,
) -> Vec<String> {
    let moved = |k: u8| {
        stored_to_typed
            .and_then(|m| m.get(&k))
            .filter(|j| **j != u32::from(k))
    };
    let mut out = Vec::new();
    for u in &walk.units {
        let kind = match u.kind {
            UnitKind::Branch => "branch",
            UnitKind::RootLocks => "root, the locks outside every branch",
            UnitKind::RootWholeScript => "root, the whole script",
            UnitKind::RootScriptless => "root, no script",
        };
        if u.kind == UnitKind::RootScriptless || u.constant {
            out.push(format!(
                "unit {} ({kind}): `{}`; takes only keep",
                u.index, u.text
            ));
            continue;
        }
        let keys = unit_keys(walk, u);
        let (text, keys) = match stored_to_typed {
            Some(m) if keys.iter().any(|&k| moved(k).is_some()) => {
                let v: Vec<String> = keys
                    .iter()
                    .map(|&k| match moved(k) {
                        Some(j) => format!("@{k} (typed @{j})"),
                        None => format!("@{k}"),
                    })
                    .collect();
                (
                    format!("`{}` (typed `{}`)", u.text, typed_text(&u.text, m)),
                    format!("keys {}", v.join(", ")),
                )
            }
            _ => (format!("`{}`", u.text), keys_text(&keys)),
        };
        out.push(format!(
            "unit {} ({kind}): {text}; {keys}; {}",
            u.index,
            unit_locks(walk, u)
        ));
        for op in MARKED_OPS {
            out.push(format!(
                "  {}: {}",
                op.name(),
                op_mark(template, &walk.units, u.index, op).text()
            ));
        }
    }
    out
}

/// A path lock as script text: `after(1312560)`, `older(52560)`.
fn lock_text(l: &PathLock) -> String {
    let v = match l.kind {
        LockKind::Height | LockKind::Time | LockKind::Blocks => l.value,
        LockKind::Seconds => i64::from(Lock::older_consensus(
            RelKind::Time,
            u16::try_from(l.value).unwrap_or(u16::MAX),
        )),
    };
    let name = if l.kind.is_absolute() {
        "after"
    } else {
        "older"
    };
    let clamped = if l.clamped { " (clamped)" } else { "" };
    format!("{name}({v}){clamped}")
}

/// The seat map line (spec §7 `decode`, r22 N4): implied maps marked
/// "seat = letter", written maps as written.
pub fn seat_map_line(header: &Header, letters: &[u8]) -> String {
    match header.seat_map {
        SeatMap::Identity => {
            let v: Vec<String> = letters
                .iter()
                .enumerate()
                .map(|(i, l)| format!("{} = `@{i}`", letter_char(*l)))
                .collect();
            format!("seat map: seat = letter: {}", v.join(", "))
        }
        SeatMap::Written(_) => {
            let v: Vec<String> = letters
                .iter()
                .enumerate()
                .map(|(i, l)| format!("`@{i}` = {}", letter_char(*l)))
                .collect();
            format!("seat map (written): {}", v.join(", "))
        }
    }
}

/// One slot's block of the slot table (spec §7 `decode`): its row, each
/// operation in words, the lock values at epoch 0, the branches it removes
/// and the keys it drops, lock-up, open, and (rows 1 on) its own-wallet mark.
pub fn slot_lines(ev: &Evaluator, s: usize, marks: Option<&[OwnMark]>) -> Vec<String> {
    let row = ev.row(s);
    let mut out = vec![if s == 0 {
        format!("slot 0: {row} (the template as written)")
    } else {
        format!("slot {s}: {row}")
    }];
    for (u, op) in row.0.iter().enumerate() {
        if *op != Op::Keep {
            out.push(format!("  unit {u} {op}: {}", op_words(*op)));
        }
    }
    if let Some(e) = ev.slot_refusal(s) {
        out.push(format!(
            "  no members: {e} (a recovery verb skips this slot and names it)"
        ));
    } else {
        match ev.member_paths(0, s) {
            Ok(paths) => {
                let mut seen = BTreeSet::new();
                let mut locks = Vec::new();
                for p in &paths {
                    for l in &p.locks {
                        if seen.insert(l.node) {
                            locks.push((l.node, lock_text(l)));
                        }
                    }
                }
                locks.sort();
                let v: Vec<String> = locks.into_iter().map(|(_, t)| t).collect();
                out.push(format!(
                    "  locks at epoch 0: {}",
                    if v.is_empty() {
                        "none".into()
                    } else {
                        v.join(", ")
                    }
                ));
            }
            Err(e) => out.push(format!("  locks at epoch 0: no member ({e})")),
        }
        if let Ok(m) = ev.member(0, s) {
            let removed: Vec<String> = m
                .removed_units
                .iter()
                .map(|u| format!("unit {u}"))
                .collect();
            out.push(format!(
                "  removes: {}",
                if removed.is_empty() {
                    "nothing".into()
                } else {
                    removed.join(", ")
                }
            ));
        }
        let dropped = dropped_keys(ev, s);
        out.push(format!(
            "  drops: {}",
            if dropped.is_empty() {
                "nothing".into()
            } else {
                dropped
                    .iter()
                    .map(|k| format!("@{k}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        ));
        let yn = |b: bool| if b { "yes" } else { "no" };
        match guard::is_lockup(ev, s) {
            Ok(b) => out.push(format!("  lock-up: {}", yn(b))),
            Err(e) => out.push(format!("  lock-up: not decided ({e})")),
        }
        match guard::open_somewhere(ev, s) {
            Ok(Some(b)) => out.push(format!("  open: {}", yn(b))),
            Ok(None) => out.push("  open: not checked".into()),
            Err(e) => out.push(format!("  open: not decided ({e})")),
        }
    }
    if s > 0 {
        let mark = marks.and_then(|m| m.get(s - 1)).copied();
        out.push(match mark {
            Some(OwnMark::Marked { open_consent: true }) => {
                "  own wallet: yes (open-consent bit set)".into()
            }
            Some(OwnMark::Marked {
                open_consent: false,
            }) => "  own wallet: yes (open-consent bit clear)".into(),
            _ => "  own wallet: no".into(),
        });
    }
    out
}

/// The keys slot 0 holds that slot s does not (spec §5a "Keys a slot
/// drops"), ascending.
pub fn dropped_keys(ev: &Evaluator, s: usize) -> Vec<u8> {
    let keys = |s: usize| -> BTreeSet<u8> {
        let mut v = Vec::new();
        if let Ok(t) = ev.shape_tree(s) {
            t.key_order(&mut v);
        }
        v.into_iter().collect()
    };
    let all = keys(0);
    let here = keys(s);
    all.difference(&here).copied().collect()
}

/// §7a "Track deadlines by hand": member (e, s)'s deadlines, one line per
/// absolute lock (its value; a time dated) and one per path with a relative
/// lock (each UTXO's confirmation plus the wait, in days at 9 minutes per
/// block). Heights are dated from `reference` when given.
pub fn deadline_lines(ev: &Evaluator, e: u64, s: usize, reference: Option<Tip>) -> Vec<String> {
    let at = format!("slot {s} at epoch {e}");
    let paths = match ev.member_key_sets(e, s) {
        Ok(p) => p,
        Err(err) => return vec![format!("{at}: no member ({err})")],
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (p, _) in &paths {
        for l in &p.locks {
            if !l.kind.is_absolute() || !seen.insert((l.kind, l.value)) {
                continue;
            }
            let v = fmt_int(i128::from(l.value));
            out.push(match l.kind {
                LockKind::Height => match reference {
                    Some(r) => format!(
                        "{at}: deadline height {v} ({})",
                        tip::height_when(l.value, r, l.origin == LockOrigin::Open)
                    ),
                    // An open row's lock is height 1, below every chain: said
                    // so without a reference tip (errata E53 nit, J1 N11).
                    None if l.origin == LockOrigin::Open => {
                        format!("{at}: deadline height {v} (any time, an open row)")
                    }
                    None => format!("{at}: deadline height {v}"),
                },
                _ => format!("{at}: deadline time {v} (≈ {})", tip::format_date(l.value)),
            });
        }
    }
    for (p, q) in &paths {
        for l in &p.locks {
            // A block `older()`: its block count and range (spec §17 row 9);
            // a time `older()` keeps "+ <n> seconds (≈ …)".
            let wait = match l.kind {
                LockKind::Blocks => blocks_wait_text(i128::from(l.value)),
                LockKind::Seconds => format!(
                    "{} (≈ {})",
                    tip::count_noun(i128::from(l.value * 512), "second"),
                    days_text(i128::from(l.value) * 512)
                ),
                _ => continue,
            };
            out.push(format!(
                "{at}: the {} path: deadline = each UTXO's confirmation + {wait}",
                q.path_text(p)
            ));
        }
    }
    out
}

/// The anchor lines (spec §7 `decode`: "anchors"): each kind with a delta
/// and an anchor, and where the anchor comes from.
pub fn anchor_lines(ev: &Evaluator) -> Vec<String> {
    use crate::tree::AbsKind;
    let axis = ev.axis();
    let mut out = Vec::new();
    for (k, header) in [
        (AbsKind::Height, axis.anchor_height),
        (AbsKind::Time, axis.anchor_time),
    ] {
        if ev.delta(k).is_none() {
            continue;
        }
        let Some(a) = ev.anchor(k) else { continue };
        let from = if header.map(i64::from) == Some(a) {
            format!("the card's anchor_{}", k.as_str())
        } else {
            "the template's after()".into()
        };
        let v = fmt_int(i128::from(a));
        out.push(match k {
            AbsKind::Height => format!("anchor: height {v} ({from})"),
            AbsKind::Time => format!("anchor: time {v}, ≈ {} ({from})", tip::format_date(a)),
        });
    }
    out
}

/// The delta line: `delta: 52,560 blocks`, `delta: 31,536,000 seconds`, or
/// `delta: none (one epoch)`.
pub fn delta_line(axis: &EpochAxis) -> String {
    let mut parts = Vec::new();
    if let Some(d) = axis.delta_height {
        parts.push(format!("{} blocks", fmt_int(i128::from(d))));
    }
    if let Some(d) = axis.delta_time {
        parts.push(format!("{} seconds", fmt_int(i128::from(d))));
    }
    if parts.is_empty() {
        "delta: none (one epoch)".into()
    } else {
        format!("delta: {}", parts.join("; "))
    }
}

/// Member (e, s) in words (spec §7 `member`: "the slot's row in words, every
/// lock's effective value (marking lowered ones), removed branches and
/// dropped keys"): its chain, its row with each operation, its script, each
/// lock (a lock below the same lock at slot 0 of the same epoch marked
/// "lowered"), the units it removes and the keys it drops.
pub fn member_lines(ev: &Evaluator, e: u64, s: usize) -> Result<Vec<String>, Error> {
    let m = ev.member(e, s)?;
    let c = m.chain;
    let mut out = vec![format!(
        "member ({e}, {s}): chain {c}, keys at /{c}/* (receive) and /{}/* (change)",
        c + 1
    )];
    let row = ev.row(s);
    out.push(if s == 0 {
        format!("slot 0: {row} (the template as written)")
    } else {
        format!("slot {s}: {row}")
    });
    for (u, op) in row.0.iter().enumerate() {
        if *op != Op::Keep {
            out.push(format!("  unit {u} {op}: {}", op_words(*op)));
        }
    }
    out.push(format!("script: {}", m.script));
    let slot0: Vec<PathLock> = ev
        .member_paths(e, 0)
        .map(|v| v.into_iter().flat_map(|p| p.locks).collect())
        .unwrap_or_default();
    let mut seen = BTreeSet::new();
    let mut locks = Vec::new();
    for p in ev.member_paths(e, s)? {
        for l in p.locks {
            if !seen.insert(l.node) {
                continue;
            }
            let mut t = lock_text(&l);
            if let Some(z) = slot0.iter().find(|z| z.node == l.node && z.kind == l.kind) {
                if l.value < z.value {
                    t.push_str(&format!(" (lowered: {} at slot 0)", lock_text(z)));
                }
            }
            locks.push((l.node, t));
        }
    }
    locks.sort();
    let v: Vec<String> = locks.into_iter().map(|(_, t)| t).collect();
    out.push(format!(
        "locks: {}",
        if v.is_empty() {
            "none".into()
        } else {
            v.join(", ")
        }
    ));
    let removed: Vec<String> = m
        .removed_units
        .iter()
        .map(|u| format!("unit {u}"))
        .collect();
    out.push(format!(
        "removes: {}",
        if removed.is_empty() {
            "nothing".into()
        } else {
            removed.join(", ")
        }
    ));
    let dropped = dropped_keys(ev, s);
    out.push(format!(
        "drops: {}",
        if dropped.is_empty() {
            "nothing".into()
        } else {
            dropped
                .iter()
                .map(|k| format!("@{k}"))
                .collect::<Vec<_>>()
                .join(", ")
        }
    ));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec PR 44 Minors re-check: the operation table's mark for a member
    /// whose P2WSH script would be over the standard size carries no
    /// "slot <s>, epoch <e>: " head (review pr44 r1 N-1).
    #[test]
    fn pr44_describe_row_script_size_mark() {
        let mark = row_check_mark(Error::RowScriptSize { slot: 2, epoch: 1 });
        assert_eq!(
            mark,
            OpMark::RowCheck(
                "its P2WSH script would be over 3,600 bytes, which is not standard".into()
            )
        );
    }
}
