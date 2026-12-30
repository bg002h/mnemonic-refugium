//! `create`'s guardrails, table prints and signer warnings (spec §4, §5,
//! §5a, §5b, §6, §7 `create`): the verdicts run in a fixed order (errata
//! E47), each refusal naming its override flag.

use md_codec::Descriptor;
use md_codec::tree::{Body, InternalKey};
use mr_codec::cost;
use mr_codec::eval::{Evaluator, Op, Tip};
use mr_codec::guard::{self, Ctx, Outcome, Verdict};
use mr_codec::header::OwnMark;
use mr_codec::tip::fmt_int;
use mr_codec::{Network, describe, render};

use super::Numbering;
use crate::api::typed::FailureKind;
use crate::app::common::Failure;

/// The consent flags of a run.
#[derive(Debug, Clone, Copy, Default)]
pub struct Consents {
    pub accept_deadline: bool,
    pub small_delta: bool,
    pub lockup_slot: bool,
    pub lockup_no_window: bool,
    pub reorder_slot: bool,
    pub far_slot: bool,
    pub open_slot: bool,
    pub accept_set_end: bool,
    pub accept_anchor: bool,
    pub accept_late_unlock: bool,
}

/// What the guardrails print, and the own-wallet marks they settle.
#[derive(Debug, Default)]
pub struct Policy {
    /// Stdout lines.
    pub lines: Vec<String>,
    /// Warnings.
    pub warnings: Vec<String>,
    /// The own-wallet marks (rows 1 … S − 1), consent bits set.
    pub marks: Option<Vec<OwnMark>>,
    /// On a card of several shapes, the row consents given that no row of
    /// this shape needs.
    pub unneeded: Vec<&'static str>,
}

/// A refusal that a flag overrides, kept until every shape of the card is
/// checked (spec §6 *Per shape*).
#[derive(Debug)]
pub struct Held {
    /// The shape.
    pub shape: usize,
    /// Its verdict.
    pub verdict: Verdict,
}

/// The one refusal of a card of several shapes: per guardrail, in the order
/// first met, every shape's lines, then why the guardrail exists and its
/// flag. `line` turns a line of a shape into card seats.
pub fn held_text(held: &[Held], line: &dyn Fn(usize, &str) -> String) -> String {
    let mut order: Vec<guard::Guard> = Vec::new();
    for h in held {
        if !order.contains(&h.verdict.guard) {
            order.push(h.verdict.guard);
        }
    }
    let mut out: Vec<String> = Vec::new();
    for g in order {
        for h in held.iter().filter(|h| h.verdict.guard == g) {
            for l in h.verdict.lines.iter().chain(&h.verdict.refusal_only) {
                let l = format!("shape {}: {}", h.shape, line(h.shape, l));
                if !out.contains(&l) {
                    out.push(l);
                }
            }
        }
        out.push(format!("why: {}", g.why()));
        if let Some(f) = g.flag() {
            out.push(format!("override: {f}"));
        }
    }
    out.join("\n")
}

/// The warning on a row consent that no row needs.
pub fn unneeded_text(flag: &str, verb: &str) -> String {
    format!("`{flag}`: no row of this card needs it at `{verb}`; the flag changes nothing")
}

impl Policy {
    /// `shape`: the shape's number on a card of several shapes, whose
    /// refusals that a flag overrides are kept in `held`.
    fn take(
        &mut self,
        shape: Option<usize>,
        held: &mut Vec<Held>,
        nb: &Numbering,
        v: &Verdict,
        given: bool,
    ) -> Result<(), Failure> {
        if let (Some(k), true, true, false) = (shape, v.refuses(), v.flag().is_some(), given) {
            held.push(Held {
                shape: k,
                verdict: v.clone(),
            });
            return Ok(());
        }
        let warn = v.outcome == Outcome::Warn;
        // A refusal and a warning are mapped once, in `create::run`; a
        // stdout line here.
        let lines = v.apply(given)?;
        for l in lines {
            if warn {
                self.warnings.push(l);
            } else {
                self.lines.push(nb.line(&l));
            }
        }
        Ok(())
    }
}

/// `--own-wallet <s,…>`: the marks of rows 1 … S − 1 (spec §6
/// "Own-wallet rows"); `None` when no row is marked. Slot 0 is the
/// creator's own wallet and is never marked (owner ruling, §9 Q22).
pub fn own_wallet(slots: &[usize], s_count: u8) -> Result<Option<Vec<OwnMark>>, Failure> {
    if slots.is_empty() {
        return Ok(None);
    }
    let n = usize::from(s_count);
    let mut marks = vec![OwnMark::Unmarked; n.saturating_sub(1)];
    for &s in slots {
        if s == 0 {
            return Err(Failure::invalid(
                "`--own-wallet 0`: slot 0 is the creator's own wallet and the reference of every test; mark rows 1 and up (§6)",
            ));
        }
        if s >= n {
            return Err(Failure::invalid(format!(
                "`--own-wallet {s}`: this table has slots 0 … {}",
                n - 1
            )));
        }
        marks[s - 1] = OwnMark::Marked {
            open_consent: false,
        };
    }
    Ok(Some(marks))
}

/// Runs the guardrails in their order (errata E47, E62 item 12): a path
/// that opens after 2140, by the earliest estimate (no override), first;
/// the minimum delta, the anchor range, the set end; then per slot the
/// open, reorder, lock-up and lock-up window tests (rows 1 on), each
/// path's opening (the far-lock test) and the deadlines of the first
/// receivable epoch; a path that opens in 2046 or later
/// (`--accept-late-unlock`) last; then the warnings.
#[allow(clippy::too_many_arguments)]
pub fn guards(
    ev: &Evaluator,
    ctx: &Ctx,
    horizon_years: u32,
    c: Consents,
    marks: Option<Vec<OwnMark>>,
    nb: &Numbering,
    network: Network,
    shape: Option<usize>,
    chain: &[Vec<String>],
    io: &mut dyn crate::app::io::Io,
    held: &mut Vec<Held>,
) -> Result<Policy, Failure> {
    let mut p = Policy {
        marks,
        ..Policy::default()
    };
    let tip = ctx.tip;
    // Late unlocks (spec §6 *Late unlocks are refused*): every path of every
    // row at the first receivable epoch. The after-2140 refusal has no
    // override and runs first; a shape with no receivable epoch, or whose
    // paths cannot be read, is left to the refusals below, which say why,
    // and to the late test's own read after them.
    let late = ev
        .try_first_receivable_epoch(tip, ctx.lead)
        .ok()
        .flatten()
        .and_then(|first| guard::late_paths(ev, first, tip).ok());
    if let Some(text) = late.as_deref().and_then(guard::past_2140_refusal) {
        if held.is_empty() {
            io.record_failure(&FailureKind::Past2140 {
                shape: shape.unwrap_or(0),
            });
        }
        return Err(Failure::invalid(text));
    }
    let mut v = guard::min_delta_verdict(ev, tip, horizon_years);
    if v.refuses() {
        v.lines.push(suggested_delta().to_owned());
    }
    p.take(shape, held, nb, &v, c.small_delta)?;
    p.take(
        shape,
        held,
        nb,
        &guard::anchor_range_verdict(ev, tip, horizon_years),
        c.accept_anchor,
    )?;
    p.take(
        shape,
        held,
        nb,
        &guard::set_end_verdict(ev, tip, horizon_years),
        c.accept_set_end,
    )?;

    let first = ev
        .try_first_receivable_epoch(tip, ctx.lead)?
        .ok_or(mr_codec::Error::NoReceivableEpoch)?;
    // Whether some row needs each row consent: a run without it would
    // refuse that row (spec §7 `create`, PR 49 (7), journeys r5 J4 N7).
    let (mut need_open, mut need_reorder, mut need_far) = (false, false, false);
    for s in 0..ev.slot_count() {
        let mark = s
            .checked_sub(1)
            .and_then(|i| p.marks.as_ref().map(|m| m[i]))
            .unwrap_or(OwnMark::Unmarked);
        let marked = matches!(mark, OwnMark::Marked { .. });
        if s >= 1 {
            let v = guard::open_verdict(ev, s, ctx, mark)?;
            need_open |= v.refuses();
            if marked && v.refuses() && c.open_slot {
                if let Some(m) = p.marks.as_mut() {
                    m[s - 1] = OwnMark::Marked { open_consent: true };
                }
            }
            p.take(shape, held, nb, &v, c.open_slot)?;
            let v = guard::reorder_verdict(ev, s, ctx, marked)?;
            need_reorder |= v.refuses();
            p.take(shape, held, nb, &v, c.reorder_slot)?;
            p.take(
                shape,
                held,
                nb,
                &guard::lockup_verdict(ev, s, ctx)?,
                c.lockup_slot,
            )?;
            p.take(
                shape,
                held,
                nb,
                &guard::lockup_window_verdict(ev, s, ctx)?,
                c.lockup_no_window,
            )?;
        }
        let mut v = guard::far_lock_verdict(ev, s, ctx)?;
        need_far |= v.refuses();
        for l in &mut v.lines {
            *l = format!("slot {s}: {l}");
        }
        p.take(shape, held, nb, &v, c.far_slot)?;
        // At `create` and `upgrade` a lock `open` set is the open test's to
        // speak for, not the deadline guardrail's (§6 "At `create` and
        // `upgrade`", errata E47; `upgrade` by spec PR 54, build readings of
        // PRs 51 and 52, item 6): for an unmarked row the open test meets it
        // again at each hand-out, and for a marked row it refused it above
        // unless `--open-slot` (which then set the row's open-consent bit).
        // So the deadline test at the first receivable epoch
        // leaves such locks out on every row, and an `--open-slot` that would
        // lift only such a lock is not needed.
        let mut v = guard::deadline_verdict(ev, first, s, tip, ctx.lead, true)?;
        for l in &mut v.lines {
            *l = format!("slot {s}, epoch {first}: {l}");
        }
        p.take(shape, held, nb, &v, c.accept_deadline)?;
    }
    // A path that opens in 2046 or later, by the earliest estimate: the last
    // guardrail of the shape. Given, the flag prints nothing more and is
    // never warned as unneeded.
    if !c.accept_late_unlock {
        let late = match late {
            Some(l) => l,
            None => guard::late_paths(ev, first, tip)?,
        };
        let v = guard::late_unlock_verdict(&late);
        // On a card of several shapes, the lowest shape that opens so late.
        if v.refuses()
            && held
                .iter()
                .all(|h| h.verdict.guard != guard::Guard::LateUnlock)
        {
            io.record_failure(&FailureKind::LateUnlock {
                shape: shape.unwrap_or(0),
            });
        }
        p.take(shape, held, nb, &v, false)?;
    }
    // A row consent no row needs is warned, never refused (spec PR 49 (7):
    // a refusal would refuse a re-mint note's own flags); `--open-slot`
    // then sets no consent bit either.
    let verb = if ctx.verb == mr_codec::guard::Verb::Upgrade {
        "upgrade"
    } else {
        "create"
    };
    for (given, needed, flag) in [
        (c.reorder_slot, need_reorder, "--reorder-slot"),
        (c.far_slot, need_far, "--far-slot"),
        (c.open_slot, need_open, "--open-slot"),
    ] {
        if given && !needed {
            // On a card of several shapes `create::run` says it, when no
            // shape needs the flag.
            if shape.is_some() {
                p.unneeded.push(flag);
            } else {
                p.warnings.push(unneeded_text(flag, verb));
            }
        }
    }
    // How far the reorder and lock-up window sweeps went (spec §6 "How far
    // `create` checks"): the line when the cap stopped some row, and
    // `--check-all-epochs`' warning when it would have stopped none.
    if let Some(l) = guard::checked_line(ev, ctx)? {
        p.lines.push(l);
    }
    if let Some(w) = guard::check_all_noop_warning(ev, ctx)? {
        p.warnings.push(w);
    }
    // An epoch-less card has the one epoch 0: nothing to choose (errata E53
    // nit; journey J1 N12).
    if ev.axis().has_axis() {
        p.lines.push(format!(
            "earliest epoch the tool will hand out (≥ {} days): {first}",
            fmt_int(i128::from(ctx_days(ctx)))
        ));
        // A command that runs as printed once its placeholders are filled
        // (review r1-M-1): the card, the network, the tip and the lead.
        // On a card with two or more shapes, the shape's (plan D9 (a)). On
        // an addendum, `--card` with each other card of its set given (spec
        // §5d *`export` on a chain*), so `current` reads the set-wide e_hi.
        p.lines.push(format!(
            "choose your receiving epoch with `mr current {}{} --network {network} --height HEIGHT --time TIME --lead LEAD{}`, HEIGHT and TIME the chain tip's and LEAD your lead",
            mr_codec::guard::CARD_PLACEHOLDER,
            shape.map_or(String::new(), |k| format!(" --shape {k}")),
            if chain.is_empty() {
                String::new()
            } else {
                format!(" {}", mr_codec::chain_text::chain_cards(chain))
            }
        ));
    }

    // The warnings (spec §5a, §6).
    for v in [
        guard::template_short_older_warning(ev),
        guard::unlocked_path_warning(ev)?,
        guard::every_path_dated_warning(ev, first, tip)?,
        guard::set_end_warning(ev, Some(tip)),
    ] {
        p.take(shape, held, nb, &v, false)?;
    }
    Ok(p)
}

/// The `--min-lead` in force, in whole days (the lead's blocks at 9
/// minutes: `Lead::from_days` keeps both forms of one day count).
fn ctx_days(ctx: &Ctx) -> i64 {
    ctx.lead.seconds / 86_400
}

/// Spec §4 P: "`create` and `upgrade` suggest 52,560 blocks (or 31,536,000 s)
/// as the default".
pub fn suggested_delta() -> &'static str {
    "the suggested delta is 52,560 blocks (or 31,536,000 s)"
}

/// Spec §5a "Taproot key path": whether a row adds or tunes a lock (the
/// notice's condition, with a spendable internal key).
pub fn row_tunes_lock(ev: &Evaluator) -> bool {
    (1..ev.slot_count()).any(|s| {
        ev.row(s)
            .0
            .iter()
            .any(|op| !matches!(op, Op::Keep | Op::Off))
    })
}

/// The echo of every row's operations against the units (spec §7 `units`:
/// "off: unit 3 = `pk(@6)` `after(…)`").
pub fn echo_rows(ev: &Evaluator) -> Vec<String> {
    let mut out = Vec::new();
    for s in 1..ev.slot_count() {
        for (u, op) in ev.row(s).0.iter().enumerate() {
            if *op == Op::Keep {
                continue;
            }
            let text = ev.units().get(u).map(|x| x.text.as_str()).unwrap_or("");
            out.push(format!("slot {s}: {op}: unit {u} = `{text}`"));
        }
    }
    out
}

/// The table's prints (spec §7 `create`, §5): each row's meaning against
/// the units, and that the table can never change for this set.
pub fn table_lines(ev: &Evaluator, marks: Option<&[OwnMark]>, source: &str) -> Vec<String> {
    let mut out = vec![format!(
        "slot table ({source}): {} slot{}",
        ev.slot_count(),
        if ev.slot_count() == 1 { "" } else { "s" }
    )];
    for s in 0..ev.slot_count() {
        out.extend(describe::slot_lines(ev, s, marks));
    }
    // Spec §5a (fold J, slice J1, Build impact (16)).
    out.push(mr_codec::chain_text::SLOT_TABLE_LINE.to_owned());
    out
}

/// `--preset classic`'s repeated rows (errata E52 R2-12; spec §5b keeps
/// them): on a template with no `older()` rows 1-14 are all keep (slot 0
/// again), and with one lock-holding unit row 16 is row 15. The warning
/// says why it matters (spec PR 30): a repeat is the slot it repeats, on
/// other keys of the same seats. `create` and `upgrade` both print it
/// (one path, `run_numbered`). `rows` are rows 1 … S − 1 over `units`
/// units. `None` when no row repeats an earlier slot.
pub fn classic_repeat_warning(
    rows: &[mr_codec::eval::Row],
    units: usize,
    ev: &Evaluator,
    tip: Tip,
    horizon_years: u32,
) -> Option<String> {
    let mut all = vec![mr_codec::eval::Row(vec![Op::Keep; units])];
    all.extend(rows.iter().cloned());
    // (slot, the first earlier slot with the same row).
    let reps: Vec<(usize, usize)> = (1..all.len())
        .filter_map(|s| (0..s).find(|t| all[*t] == all[s]).map(|t| (s, t)))
        .collect();
    if reps.is_empty() {
        return None;
    }
    let mut groups: Vec<(usize, usize, usize)> = Vec::new();
    for (s, t) in reps.iter().copied() {
        match groups.last_mut() {
            Some((_, last, target)) if *target == t && *last + 1 == s => *last = s,
            _ => groups.push((s, s, t)),
        }
    }
    let text: Vec<String> = groups
        .iter()
        .map(|(a, b, t)| {
            if a == b {
                format!("slot {a} repeats slot {t}")
            } else {
                format!("slots {a}-{b} repeat slot {t}")
            }
        })
        .collect();
    let slots = ev.slot_count() as u64;
    let cost = guard::scan_cost(guard::e_hi(ev, tip, horizon_years) + 1, slots);
    Some(format!(
        "`--preset classic` repeats rows on this template: {}; a repeated slot has, at every epoch, the same spending paths and locks as the slot it repeats at that epoch, on other keys of the same seats, so funds moved to it from that slot within one epoch can be spent by the same seats at the same times, though it looks like a different wallet; the heir scans every repeat like any other slot (the default scan: {} descriptors for {slots} slots, {}, of which {} slots are distinct rows); spec §5b keeps these rows as they are: `--preset none` gives one slot, and `--slots` a table whose rows differ",
        text.join(", "),
        fmt_int(i128::from(cost.descriptors)),
        scan_time(cost.descriptors),
        all.len() - reps.len()
    ))
}

/// [`classic_repeat_warning`] for a `--shapes` block's `slots classic`
/// (spec §5b), in the block's own keys: `--preset` and `--slots` are
/// refused with `--shapes`.
pub fn classic_repeat_warning_block(
    rows: &[mr_codec::eval::Row],
    units: usize,
    ev: &Evaluator,
    tip: Tip,
    horizon_years: u32,
) -> Option<String> {
    classic_repeat_warning(rows, units, ev, tip, horizon_years).map(|w| {
        w.replacen("`--preset classic`", "`slots classic`", 1)
            .replacen(
                "`--preset none` gives one slot, and `--slots` a table",
                "`slots none` gives one slot, and `slots FILE` a table",
                1,
            )
    })
}

/// A scan of `descriptors` descriptors in words, by `export`'s estimator
/// (errata E52 R2-32: `create` and `export` agree).
pub fn scan_time(descriptors: u64) -> String {
    mr_codec::export::duration_text(mr_codec::export::descriptors_scan_seconds(descriptors))
}

/// The heir's default and exhaustive scan sizes (spec §7 `create`).
pub fn scan_lines(ev: &Evaluator, tip: Tip, horizon_years: u32) -> Vec<String> {
    let slots = ev.slot_count() as u64;
    let hi = guard::e_hi(ev, tip, horizon_years);
    let d = guard::scan_cost(hi + 1, slots);
    let all = ev.last_existing_epoch().map_or(1, |l| l + 1);
    let x = guard::scan_cost(all, slots);
    let desc = |n: u64| {
        format!(
            "{} descriptors for {slots} slot{}, {}",
            fmt_int(i128::from(n)),
            if slots == 1 { "" } else { "s" },
            scan_time(n)
        )
    };
    // A card with no epoch axis has the one epoch 0: no range to print
    // (errata E53 nit; journeys J1 N12, J5 N-5).
    let default = if ev.axis().has_axis() && hi > 0 {
        format!(
            "the heir's default scan (horizon {horizon_years} years): epochs 0 … {hi}, {}",
            desc(d.descriptors)
        )
    } else if ev.axis().has_axis() {
        format!(
            "the heir's default scan (horizon {horizon_years} years): epoch 0 only, {}",
            desc(d.descriptors)
        )
    } else {
        format!(
            "the heir's default scan: epoch 0 only (this card has no epoch axis), {}",
            desc(d.descriptors)
        )
    };
    vec![
        default,
        format!(
            "the exhaustive scan: {} epoch{}, {} descriptors, {}",
            fmt_int(i128::from(all)),
            if all == 1 { "" } else { "s" },
            fmt_int(i128::from(x.descriptors)),
            scan_time(x.descriptors)
        ),
    ]
}

/// The spending cost of every row at the first receivable epoch (spec §7
/// `create`, "Spending cost"), and each member's minimum sensible deposit
/// (spec §6) when `deposit` (`upgrade` prints none, §6, r21 N2).
pub fn cost_lines(
    ev: &Evaluator,
    first: u64,
    min_deposit: Option<u64>,
    nb: &Numbering,
    deposit: bool,
) -> Result<Vec<String>, Failure> {
    // Slots whose blocks are the same but for the member label are one
    // block, as the set-end warnings group them (errata E52 R2-38).
    let mut groups: Vec<(Vec<usize>, Vec<String>, String)> = Vec::new();
    for s in 0..ev.slot_count() {
        let m = ev.member(first, s)?;
        let costs = cost::tree_costs(m.tree()?)?;
        let lines: Vec<String> = cost::cost_lines(&costs)
            .iter()
            .map(|l| format!("  {}", nb.line(l)))
            .collect();
        let largest = costs.iter().map(|c| c.weight_wu).max().unwrap_or(0);
        let dep = cost::min_deposit_line(largest, min_deposit);
        match groups.iter_mut().find(|g| g.1 == lines && g.2 == dep) {
            Some(g) => g.0.push(s),
            None => groups.push((vec![s], lines, dep)),
        }
    }
    let mut out = Vec::new();
    for (slots, lines, dep) in groups {
        let who = if slots.len() == 1 {
            format!("member ({first}, {})", slots[0])
        } else {
            format!("members ({first}, {})", slot_ranges(&slots))
        };
        out.push(format!("spending cost of {who}:"));
        out.extend(lines);
        if deposit {
            out.push(format!("  {who}: {dep}"));
        }
    }
    Ok(out)
}

/// Ascending slots as ranges: `1-14, 16`.
fn slot_ranges(slots: &[usize]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < slots.len() {
        let mut j = i;
        while j + 1 < slots.len() && slots[j + 1] == slots[j] + 1 {
            j += 1;
        }
        parts.push(if j > i {
            format!("{}-{}", slots[i], slots[j])
        } else {
            slots[i].to_string()
        });
        i = j + 1;
    }
    parts.join(", ")
}

/// The number of keys in the template's BIP 388 policy: its placeholders,
/// and a `UNSPENDABLE(liana)` internal key (spec §7 presets, r38 N-11).
pub fn key_count(template: &Descriptor) -> usize {
    let liana = matches!(
        template.tree.body,
        Body::Tr {
            internal_key: InternalKey::LianaUnspendable,
            ..
        }
    );
    usize::from(template.n) + usize::from(liana)
}

/// Whether the template is a `tr()` with a tap leaf (Jade signs taproot by
/// key path only, spec §7 presets).
pub fn has_tap_leaf(template: &Descriptor) -> bool {
    matches!(template.tree.body, Body::Tr { tree: Some(_), .. })
}

/// Whether the template's internal key is the bare NUMS point.
pub fn bare_nums(template: &Descriptor) -> bool {
    matches!(
        template.tree.body,
        Body::Tr {
            internal_key: InternalKey::NumsPoint,
            ..
        }
    )
}

/// The Jade depth limit (`MAX_DESCRIPTOR_ALLOWED_DEPTH`).
pub const JADE_MAX_DEPTH: u32 = 12;

/// The first template length Jade may refuse (`MAX_DESCRIPTOR_SCRIPT_LEN
/// 512`: whether exactly 512 fits depends on a terminator, so `mr` warns
/// from 512).
pub const JADE_WARN_LEN: usize = 512;

/// The signer lines and warnings (spec §7 presets): Jade's tap-leaf,
/// key-count, template-length and depth warnings, the key count with the
/// other signers' caps, and the bare-NUMS warning.
pub fn signer_prints(
    template: &Descriptor,
    ev: &Evaluator,
    tip: Tip,
    first: u64,
    horizon_years: u32,
    network: Network,
) -> (Vec<String>, Vec<String>) {
    let mut lines = Vec::new();
    let mut warnings = Vec::new();
    let keys = key_count(template);
    let liana = matches!(
        template.tree.body,
        Body::Tr {
            internal_key: InternalKey::LianaUnspendable,
            ..
        }
    );
    lines.push(format!(
        "the policy has {keys} key{}{}",
        if keys == 1 { "" } else { "s" },
        if liana {
            ", the `UNSPENDABLE(liana)` internal key included"
        } else {
            ""
        }
    ));
    if keys > 15 {
        lines.push(
            "Ledger registers at most 15 keys (`MAX_N_KEYS_IN_WALLET_POLICY`), BitBox02 at most 20 (`MAX_KEYS`), Coldcard at most 15 in a `multi`/`sortedmulti` (`MAX_SIGNERS`), 20 in `wsh()` miniscript and 34 in `tr()` (`MAX_TR_SIGNERS`)"
                .to_owned(),
        );
        warnings.push("Jade cannot register this set (more than 15 keys)".to_owned());
    }
    if bare_nums(template) {
        warnings.push(
            "a bare NUMS internal key is not a BIP 388 key: Ledger and BitBox02 cannot register this policy; use `UNSPENDABLE(liana)`"
                .to_owned(),
        );
    }
    if has_tap_leaf(template) {
        warnings.push(
            "Jade cannot sign this set's tap leaves: use Jade only with a `wsh()` set".to_owned(),
        );
        return (lines, warnings);
    }
    // Spec §7 *Template presets* (journeys r6 J2 N2; build readings of PR
    // 50, item 1): a set over 15 keys gets no per-member Jade line, since
    // Jade registers none of its members; its set-wide lines above (the
    // 15-key line, the bare-NUMS and tap-leaf warnings) all still print.
    if keys > 15 {
        return (lines, warnings);
    }
    // Every member of every slot at the first receivable epoch and at the
    // last epoch in the horizon (spec §7 presets, r28 N-1).
    let last = guard::e_hi(ev, tip, horizon_years).max(first);
    let mut epochs = vec![first];
    if last != first {
        epochs.push(last);
    }
    let (mut total, mut over) = (0usize, 0usize);
    for &e in &epochs {
        for s in 0..ev.slot_count() {
            let Ok(m) = ev.member(e, s) else { continue };
            let Ok(pol) = render::bip388_policy(template, &m, network, &[]) else {
                continue;
            };
            total += 1;
            let text = pol.display_only().0;
            let len = text.chars().count();
            let depth = render::jade_depth(text);
            let mut parts = Vec::new();
            if len >= JADE_WARN_LEN {
                parts.push(format!(
                    "template {} characters as a BIP 388 policy with keys passed separately (limit 511)",
                    fmt_int(len as i128)
                ));
            }
            if depth > JADE_MAX_DEPTH {
                parts.push(format!("depth {depth} (limit {JADE_MAX_DEPTH})"));
            }
            if !parts.is_empty() {
                over += 1;
                warnings.push(format!(
                    "Jade cannot register member ({e}, {s}): {}",
                    parts.join(" / ")
                ));
            }
        }
    }
    if total > 0 && over == total {
        warnings.push("Jade cannot register any member of this set".to_owned());
    }
    (lines, warnings)
}
