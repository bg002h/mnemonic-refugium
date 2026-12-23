//! Public declaration normalization and conditional analysis, with no effects.

use crate::api::Network;
use crate::api::plan::*;

mod graph;
mod holders;
mod issues;
mod normalize;
mod paths;

pub(crate) fn analyze(req: &PlanRequest, network: Network) -> PlanAnalysis {
    let mut normalized = normalize::normalize(req, network);
    paths::populate(&mut normalized, &paths::Options::default());
    holders::populate(&mut normalized);
    normalized.analysis
}

#[cfg(test)]
mod tests;
