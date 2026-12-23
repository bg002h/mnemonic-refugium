//! Holder facts over checked public paths and a complete supported graph.

use super::{
    graph::{self, Graph},
    issues::{Location as At, Problems, known},
    normalize::{Normalized, Shape},
};
use crate::{
    api::plan::*,
    spending::{self, Signs},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Options {
    #[cfg(test)]
    pub budget: Option<u32>,
    #[cfg(test)]
    pub observations: std::cell::RefCell<Vec<(PlanId, usize, u32)>>,
}

impl Options {
    fn budget(&self) -> u32 {
        #[cfg(test)]
        if let Some(budget) = self.budget {
            return budget;
        }
        PLAN_COLLABORATOR_STEPS
    }
    fn record(&self, _person: PlanId, _path: usize, _steps: u32) {
        #[cfg(test)]
        self.observations
            .borrow_mut()
            .push((_person, _path, _steps));
    }
}

struct Facts {
    seats: Vec<PlanSeatView>,
    alone: Vec<PlanAloneRow>,
    needs: Vec<PlanNeeds>,
    creator: PlanCreator,
}

fn project(
    graph: &Graph,
    witness: &BTreeSet<u8>,
    creator: bool,
) -> Result<(Vec<PlanId>, Vec<PlanRootLetters>), String> {
    let parts = spending::project_witness(witness, |seat| {
        let group = *graph.seats.get(&seat)?;
        let letter = match &graph.groups.get(&group)?.letter {
            PlanInput::Declared(letter) => *letter,
            PlanInput::Unentered => return None,
        };
        let root = graph.root_seats.get(&seat).copied().filter(|_| creator);
        Some((group, letter, root))
    })
    .ok_or("retained witness lacks a declared group or root letter")?;
    Ok((
        parts.held_groups,
        parts
            .from_roots
            .into_iter()
            .map(|(root, letters)| PlanRootLetters {
                root: graph.roots[root],
                letters,
            })
            .collect(),
    ))
}

fn facts(
    graph: &Graph,
    shape: &Shape,
    paths: &[PlanPath],
    mappings: &[PlanMapping],
    roles: &[PlanRole],
    at: At,
    options: &Options,
) -> Result<Facts, String> {
    let pairs = shape
        .spending
        .as_ref()
        .ok_or("known public paths lack their checked signing rules")?;
    if pairs.len() != paths.len() {
        return Err("checked and public path counts differ".into());
    }
    let map = &shape.template.local_to_stored;
    let seats: BTreeSet<u8> = map.iter().copied().collect();
    let keys: Vec<BTreeSet<u8>> = pairs
        .iter()
        .map(|(p, _)| p.keys.iter().map(|&i| map[usize::from(i)]).collect())
        .collect();
    let signs: Vec<_> = pairs
        .iter()
        .map(|(path, q)| Signs::from_local(&shape.evaluator, Some(map), q, path))
        .collect();
    let ids: BTreeMap<_, _> = mappings.iter().map(|m| (m.stored, m.id)).collect();
    let mut seat_rows = Vec::new();
    for &stored in &seats {
        seat_rows.push(PlanSeatView {
            seat: ids[&stored],
            stored,
            group: graph.seats[&stored],
            holders: graph
                .role_seats
                .iter()
                .enumerate()
                .filter(|(_, held)| held.contains(&stored))
                .map(|(role, _)| PlanHolder {
                    person: roles[role].person,
                    role,
                })
                .collect(),
            paths: keys
                .iter()
                .enumerate()
                .filter(|(_, p)| p.contains(&stored))
                .map(|(j, _)| j + 1)
                .collect(),
        });
    }
    let all_people: BTreeSet<u8> = graph
        .people
        .iter()
        .flat_map(|p| p.closed.iter().copied())
        .collect();
    let mut alone = Vec::new();
    let held_sets: Vec<_> = graph.people.iter().map(|p| p.closed.clone()).collect();
    for (person_index, person) in graph.people.iter().enumerate() {
        let signs_nothing = person.closed.is_disjoint(&seats);
        let mut cells = Vec::new();
        if !signs_nothing {
            for (j, signs) in signs.iter().enumerate() {
                let mut steps = 0;
                let cell = if signs
                    .satisfied_precise(&person.closed)
                    .map_err(|e| format!("holder count failed: {e:?}"))?
                {
                    PlanFact::KnownUnderPlan(PlanAloneCell::Alone)
                } else if person.closed.is_disjoint(&keys[j])
                    || !signs
                        .satisfied_precise(&all_people)
                        .map_err(|e| format!("union count failed: {e:?}"))?
                {
                    PlanFact::KnownUnderPlan(PlanAloneCell::Never)
                } else {
                    match spending::collaborators(
                        &held_sets,
                        person_index,
                        Some(options.budget()),
                        |held| signs.satisfied_precise(held),
                    ) {
                        Ok(result) => {
                            steps = result.steps;
                            PlanFact::KnownUnderPlan(result.others.map_or(
                                PlanAloneCell::Never,
                                |others| {
                                    PlanAloneCell::With(
                                        others.into_iter().map(|i| graph.people[i].id).collect(),
                                    )
                                },
                            ))
                        }
                        Err(spending::CollaborationFailure::Limit(used)) => {
                            steps = used;
                            let mut issues = Problems::default();
                            issues.unavailable(
                                at,
                                PlanIssueCode::CollaboratorLimit,
                                "collaborator search reached its candidate budget before a proof",
                            );
                            issues.fact(None, at)
                        }
                        Err(spending::CollaborationFailure::Counting(e)) => {
                            return Err(format!("collaborator counting failed: {e:?}"));
                        }
                    }
                };
                options.record(person.id, j + 1, steps);
                cells.push(cell);
            }
        }
        alone.push(PlanAloneRow {
            person: person.id,
            signs_nothing,
            cells,
        });
    }
    let mut needs = Vec::new();
    for (j, signs) in signs.iter().enumerate() {
        if paths[j].quorum < 2 {
            continue;
        }
        for (person_index, person) in graph.people.iter().enumerate() {
            if !signs
                .satisfied_precise(&person.closed)
                .map_err(|e| format!("needs count failed: {e:?}"))?
            {
                continue;
            }
            let witness = spending::minimal_witness(&keys[j], &person.closed, |held| {
                signs.satisfied_precise(held)
            })
            .map_err(|e| format!("witness count failed: {e:?}"))?;
            let (held_groups, from_roots) =
                project(graph, &witness, person_index == graph.creator)?;
            needs.push(PlanNeeds {
                path: j + 1,
                quorum: paths[j].quorum,
                person: person.id,
                held_groups,
                from_roots,
            });
        }
    }
    let creator = &graph.people[graph.creator];
    let verdict = match spending::creator(&seats, &creator.direct, &creator.closed, &keys) {
        spending::Creator::Holds => PlanCreator::Holds,
        spending::Creator::Never => PlanCreator::NoHeldSeatOrRegrowPath,
        spending::Creator::Regrow(j) => {
            let (_, roots) = project(graph, &keys[j], true)?;
            if roots.is_empty() {
                return Err("regrown path has no root-attributed seat".into());
            }
            PlanCreator::Regrow { path: j + 1, roots }
        }
    };
    Ok(Facts {
        seats: seat_rows,
        alone,
        needs,
        creator: verdict,
    })
}

pub(super) fn populate(normalized: &mut Normalized) {
    populate_with(normalized, &Options::default());
}

pub(super) fn populate_with(normalized: &mut Normalized, options: &Options) {
    let graph = graph::validate(&normalized.analysis, &normalized.templates);
    let Normalized {
        analysis, shapes, ..
    } = normalized;
    for (index, (refuge, shape)) in analysis.refuges.iter_mut().zip(shapes.iter()).enumerate() {
        let id = refuge.id;
        let at = At::field("refuges").at(index).in_refuge(
            (analysis.basis.refuges.iter().filter(|r| r.id == id).count() == 1).then_some(id),
        );
        let mut problems = Problems::from_fact(&refuge.paths);
        problems.add_fact(&graph);
        let mut values = None;
        if let (Some(graph), Some(shape), Some(paths), Some(mappings), PlanInput::Declared(roles)) = (
            known(&graph),
            shape.as_ref(),
            known(&refuge.paths),
            known(&analysis.mappings),
            &analysis.basis.roles,
        ) {
            match facts(graph, shape, paths, mappings, roles, at, options) {
                Ok(facts) => values = Some(facts),
                Err(detail) => problems.unavailable(at, PlanIssueCode::InternalInvariant, detail),
            }
        }
        if let Some(facts) = values {
            refuge.seats = problems.clone().fact(Some(facts.seats), at);
            refuge.alone = problems.clone().fact(Some(facts.alone), at);
            refuge.needs = problems.clone().fact(Some(facts.needs), at);
            refuge.creator = problems.fact(Some(facts.creator), at);
        } else {
            refuge.seats = problems.clone().fact(None, at);
            refuge.alone = problems.clone().fact(None, at);
            refuge.needs = problems.clone().fact(None, at);
            refuge.creator = problems.fact(None, at);
        }
    }
}
