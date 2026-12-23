//! Checked slot-zero analysis. The caller cannot supply a tree or a fault.

use super::{
    issues::{Location as At, Problems, known, pending},
    normalize::{Normalized, Shape},
};
#[cfg(test)]
use crate::paths::CountingFailure;
use crate::{
    Error,
    api::plan::*,
    eval::Tip,
    paths::{LockKind, Path, Quorum},
    spending::{self, Signs},
    tree::ENode,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Options {
    #[cfg(test)]
    pub fault: Option<Fault>,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(super) enum Fault {
    MissingMapping,
    ReusedId,
    IdBeyondLimit,
    ChangedSlotZero,
    Counting,
    NoWitness,
    Collapsed,
}

fn unique_ids(tree: &ENode, limit: u32, seen: &mut BTreeSet<u32>) -> bool {
    tree.id < limit
        && seen.insert(tree.id)
        && tree.children().iter().all(|c| unique_ids(c, limit, seen))
}

/// Validate the exact evaluator subsequently used for both collapsed and exact
/// signing computations. Borrowing it immutably prevents mutation between them.
fn prerequisites(shape: &Shape, mappings: &[PlanMapping]) -> bool {
    let ev = &shape.evaluator;
    let walk = &shape.template.walk;
    let Ok(tree) = ev.shape_tree(0) else {
        return false;
    };
    if tree != &walk.root
        || tree != &ev.walk().root
        || ev.template_id_limit() != walk.next_id
        || ev.axis() != shape.axis
        || ev.slot_count() != shape.rows.len() + 1
        || shape
            .rows
            .iter()
            .enumerate()
            .any(|(i, row)| ev.row(i + 1) != *row)
        || !unique_ids(tree, walk.next_id, &mut BTreeSet::new())
    {
        return false;
    }
    let mut order = Vec::new();
    tree.key_order(&mut order);
    let keys: BTreeSet<u8> = order.into_iter().collect();
    let map = &shape.template.local_to_stored;
    let all: BTreeMap<u8, PlanId> = mappings.iter().map(|m| (m.stored, m.id)).collect();
    all.len() == mappings.len()
        && mappings.iter().map(|m| m.id).collect::<BTreeSet<_>>().len() == mappings.len()
        && map.len() == keys.len()
        && keys.iter().copied().eq((0..map.len()).map(|i| i as u8))
        && map.iter().copied().collect::<BTreeSet<_>>().len() == map.len()
        && map.iter().all(|i| all.contains_key(i))
}

fn conditions(path: &Path, tip: &PlanTip) -> Option<Vec<PlanCondition>> {
    let mut out = Vec::new();
    for kind in [
        LockKind::Height,
        LockKind::Time,
        LockKind::Blocks,
        LockKind::Seconds,
    ] {
        if let Some(value) = path
            .locks
            .iter()
            .filter(|l| l.kind == kind)
            .map(|l| l.value)
            .max()
        {
            let value = u32::try_from(value).ok()?;
            out.push(match kind {
                LockKind::Height => PlanCondition::Height {
                    block: value,
                    reached: value <= tip.height,
                },
                LockKind::Time => PlanCondition::Time {
                    seconds: value,
                    reached: value < tip.median_time,
                },
                LockKind::Blocks => PlanCondition::WaitBlocks(value),
                LockKind::Seconds => PlanCondition::WaitSeconds(value.checked_mul(512)?),
            });
        }
    }
    Some(out)
}

// Public path facts and their original checked local signing rules.
type ComputedPaths = (Vec<PlanPath>, Vec<(Path, Quorum)>);

fn computed(
    shape: &Shape,
    mappings: &[PlanMapping],
    timing: &PlanTiming,
    epoch: u64,
    _options: &Options,
) -> Result<ComputedPaths, (PlanIssueCode, String)> {
    let invariant = |detail: &str| (PlanIssueCode::InternalInvariant, detail.to_owned());
    if !prerequisites(shape, mappings) {
        return Err(invariant(
            "slot-zero tree IDs or complete seat mapping invariant failed",
        ));
    }
    let enumerated = shape.evaluator.member_key_sets(epoch, 0);
    #[cfg(test)]
    let enumerated = if matches!(_options.fault, Some(Fault::Collapsed)) {
        Err(Error::TooManyPaths(crate::paths::MAX_PATHS))
    } else {
        enumerated
    };
    let enumerated = enumerated.map_err(|e| match e {
        Error::TooManyPaths(_) => (PlanIssueCode::CollapsedPathLimit, e.to_string()),
        _ => invariant(&format!("checked slot-zero path evaluation failed: {e}")),
    })?;
    let map = &shape.template.local_to_stored;
    let ids: BTreeMap<u8, PlanId> = mappings.iter().map(|m| (m.stored, m.id)).collect();
    let output = enumerated
        .iter()
        .enumerate()
        .map(|(number, (path, quorum))| {
            let keys: BTreeSet<u8> = path.keys.iter().map(|&i| map[usize::from(i)]).collect();
            let signs = Signs::from_local(&shape.evaluator, Some(map), quorum, path);
            let count = signs.fewest_precise();
            #[cfg(test)]
            let count = if matches!(_options.fault, Some(Fault::Counting)) {
                Err(CountingFailure::Limit)
            } else if matches!(_options.fault, Some(Fault::NoWitness)) {
                Ok(None)
            } else {
                count
            };
            let count = count
                .map_err(|e| invariant(&format!("exact signing recurrence failed: {e:?}")))?
                .ok_or_else(|| {
                    invariant("a collapsed path has no signing witness with all its seats")
                })?;
            Ok(PlanPath {
                number: number + 1,
                seats: keys.iter().map(|i| ids[i]).collect(),
                quorum: count,
                who: spending::who_kind(&keys, &signs),
                conditions: conditions(path, &timing.tip)
                    .ok_or_else(|| invariant("lock value is outside its checked domain"))?,
                opens: spending::opening_parts(
                    Tip {
                        height: i64::from(timing.tip.height),
                        time: i64::from(timing.tip.median_time),
                    },
                    &path.locks,
                ),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((output, enumerated))
}

#[cfg(test)]
fn inject(shape: &mut Shape, fault: Option<Fault>, layout: &PlanLayout, base: u16) {
    match fault {
        Some(Fault::MissingMapping) => {
            shape.template.local_to_stored.pop();
        }
        Some(Fault::ReusedId | Fault::IdBeyondLimit) => {
            let root_id = shape.template.walk.root.id;
            let limit = shape.template.walk.next_id;
            let child = &mut shape.template.walk.root.children_mut()[0];
            child.id = if matches!(fault, Some(Fault::ReusedId)) {
                root_id
            } else {
                limit
            };
            shape.evaluator = crate::eval::Evaluator::from_walk(
                shape.template.walk.clone(),
                shape.axis,
                shape.rows.clone(),
            )
            .expect("fault fixture still builds an evaluator")
            .with_chain(layout.total_slots, base);
        }
        Some(Fault::ChangedSlotZero) => {
            let mut walk = shape.template.walk.clone();
            walk.root.id = walk.next_id;
            walk.next_id += 1;
            shape.evaluator =
                crate::eval::Evaluator::from_walk(walk, shape.axis, shape.rows.clone())
                    .expect("distinct tree fixture still builds an evaluator")
                    .with_chain(layout.total_slots, base);
        }
        _ => {}
    }
}

pub(super) fn populate(normalized: &mut Normalized, options: &Options) {
    let Normalized {
        analysis, shapes, ..
    } = normalized;
    let mut aggregate = Problems::default();
    let mut count = 0;
    for (index, (refuge, shape)) in analysis
        .refuges
        .iter_mut()
        .zip(shapes.iter_mut())
        .enumerate()
    {
        let id = analysis.basis.refuges[index].id;
        let at = At::field("refuges").at(index).in_refuge(
            (analysis.basis.refuges.iter().filter(|r| r.id == id).count() == 1).then_some(id),
        );
        let mut problems = Problems::from_fact(&refuge.timing);
        problems.add_fact(&analysis.mappings);
        let mut value = None;
        if let Some(timing) = known(&refuge.timing) {
            match timing.epoch {
                PlanEpoch::NoQualifyingEpoch => problems.unavailable(
                    at,
                    PlanIssueCode::NoQualifyingEpoch,
                    "no first-receivable epoch qualifies",
                ),
                PlanEpoch::Selected(epoch) => {
                    if let (Some(shape), Some(mappings)) =
                        (shape.as_mut(), known(&analysis.mappings))
                    {
                        #[cfg(test)]
                        inject(
                            shape,
                            options.fault,
                            known(&analysis.layout).expect("known timing requires layout"),
                            known(&refuge.normalized)
                                .expect("known timing requires normalized refuge")
                                .slot_base,
                        );
                        match computed(shape, mappings, timing, epoch, options) {
                            Ok((paths, spending)) => {
                                count += paths.len();
                                value = Some(paths);
                                shape.spending = Some(spending);
                            }
                            Err((code, detail)) => problems.unavailable(at, code, detail),
                        }
                    }
                }
            }
        }
        refuge.paths = problems.fact(value, at);
        aggregate.add_fact(&refuge.paths);
        let dependent = Problems::from_fact(&refuge.paths);
        refuge.seats = pending(dependent.clone(), at);
        refuge.alone = pending(dependent.clone(), at);
        refuge.needs = pending(dependent.clone(), at);
        refuge.creator = pending(dependent, at);
    }
    if analysis.refuges.is_empty() {
        aggregate.missing(At::field("refuges"));
    }
    analysis.counts.paths = aggregate.fact(Some(count), At::field("refuges"));
}

#[cfg(test)]
pub(super) fn test_analyze(req: &PlanRequest, fault: Option<Fault>) -> PlanAnalysis {
    let mut normalized = super::normalize::normalize(req, crate::Network::Signet);
    populate(&mut normalized, &Options { fault });
    super::holders::populate(&mut normalized);
    normalized.analysis
}
