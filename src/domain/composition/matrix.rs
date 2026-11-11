// [LAYER: DOMAIN]
//! Workload-level Commission 10 composition result contracts.

use serde::{Deserialize, Serialize};

use crate::domain::predictive::TransitionKind;
use crate::domain::simulation::{ExecutionStrategy, SimulationReport, WorkloadPattern};

use super::CompositionPolicyRunReport;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompositionExperimentReport {
    pub workload: WorkloadPattern,
    pub transition: Option<TransitionKind>,
    pub seed: u64,
    pub request_count: usize,
    pub static_best_strategy: ExecutionStrategy,
    pub fixed_reports: Vec<SimulationReport>,
    pub policy_runs: Vec<CompositionPolicyRunReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompositionStudyMatrix {
    pub seed: u64,
    pub request_count: usize,
    pub experiments: Vec<CompositionExperimentReport>,
}
