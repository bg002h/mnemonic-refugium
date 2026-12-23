//! Fact-local dependency failures; combining never turns unknown into a value.

use crate::api::plan::*;

#[derive(Clone, Copy)]
pub(super) struct Location {
    pub field: &'static str,
    pub refuge: Option<PlanId>,
    pub index: Option<usize>,
    pub source: Option<PlanId>,
    pub line: Option<usize>,
}

impl Location {
    pub fn field(field: &'static str) -> Self {
        Self {
            field,
            refuge: None,
            index: None,
            source: None,
            line: None,
        }
    }
    pub fn at(self, index: usize) -> Self {
        Self {
            index: Some(index),
            ..self
        }
    }
    pub fn in_refuge(self, refuge: Option<PlanId>) -> Self {
        Self { refuge, ..self }
    }
    pub fn text(self, source: PlanId, line: Option<usize>) -> Self {
        Self {
            source: Some(source),
            line,
            ..self
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Problems {
    rank: u8,
    issues: Vec<PlanIssue>,
}

impl Problems {
    fn push(&mut self, rank: u8, at: Location, code: PlanIssueCode, detail: impl Into<String>) {
        self.rank = self.rank.max(rank);
        let issue = PlanIssue {
            code,
            refuge: at.refuge,
            field: at.field.into(),
            input_index: at.index,
            source: at.source,
            line: at.line,
            detail: detail.into(),
        };
        if !self.issues.contains(&issue) {
            self.issues.push(issue);
        }
    }
    pub fn invalid(&mut self, at: Location, code: PlanIssueCode, detail: impl Into<String>) {
        self.push(3, at, code, detail);
    }
    pub fn missing(&mut self, at: Location) {
        self.push(
            2,
            at,
            PlanIssueCode::Missing,
            "required declaration is unentered",
        );
    }
    pub fn unavailable(&mut self, at: Location, code: PlanIssueCode, detail: impl Into<String>) {
        self.push(1, at, code, detail);
    }
    pub fn add(&mut self, other: &Self) {
        self.rank = self.rank.max(other.rank);
        for issue in &other.issues {
            if !self.issues.contains(issue) {
                self.issues.push(issue.clone());
            }
        }
    }
    pub fn from_fact<T>(fact: &PlanFact<T>) -> Self {
        match fact {
            PlanFact::KnownUnderPlan(_) => Self::default(),
            PlanFact::Invalid(issues) => Self {
                rank: 3,
                issues: issues.clone(),
            },
            PlanFact::Incomplete(issues) => Self {
                rank: 2,
                issues: issues.clone(),
            },
            PlanFact::Unavailable(issues) => Self {
                rank: 1,
                issues: issues.clone(),
            },
        }
    }
    pub fn add_fact<T>(&mut self, fact: &PlanFact<T>) {
        self.add(&Self::from_fact(fact));
    }
    pub fn is_empty(&self) -> bool {
        self.issues.is_empty()
    }
    pub fn fact<T>(mut self, value: Option<T>, at: Location) -> PlanFact<T> {
        if self.issues.is_empty() {
            if let Some(value) = value {
                return PlanFact::KnownUnderPlan(value);
            }
            self.unavailable(
                at,
                PlanIssueCode::InternalInvariant,
                "missing computed value without a prerequisite issue",
            );
        }
        // Stable sort preserves discovery order for the same field/list element.
        self.issues
            .sort_by_key(|issue| (field_order(&issue.field), issue.input_index));
        match self.rank {
            3 => PlanFact::Invalid(self.issues),
            2 => PlanFact::Incomplete(self.issues),
            _ => PlanFact::Unavailable(self.issues),
        }
    }
}

fn field_order(field: &str) -> usize {
    [
        "id", "context", "tip", "policy", "refuges", "seats", "groups", "people", "roles",
    ]
    .iter()
    .position(|name| field.split('.').next() == Some(name))
    .unwrap_or(9)
}

pub(super) fn input<'a, T>(
    value: &'a PlanInput<T>,
    at: Location,
    issues: &mut Problems,
) -> Option<&'a T> {
    match value {
        PlanInput::Declared(v) => Some(v),
        PlanInput::Unentered => {
            issues.missing(at);
            None
        }
    }
}

pub(super) fn known<T>(fact: &PlanFact<T>) -> Option<&T> {
    match fact {
        PlanFact::KnownUnderPlan(v) => Some(v),
        _ => None,
    }
}

/// Placeholder for the holder facts that `normalize` and `paths` set before
/// `holders::populate` runs. `analyze` always runs it, and it overwrites every
/// refuge's `seats`, `alone`, `needs` and `creator`, so this text reaches no result.
pub(super) fn pending<T>(mut issues: Problems, at: Location) -> PlanFact<T> {
    if issues.is_empty() {
        issues.unavailable(
            at,
            PlanIssueCode::InternalInvariant,
            "public-plan spending/holder computation not implemented (temporary scaffold)",
        );
    }
    issues.fact(None, at)
}
