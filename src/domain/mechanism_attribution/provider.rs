// [LAYER: DOMAIN]
//! Provider-cost sweep inputs and results.

use serde::{Deserialize, Serialize};

use crate::domain::simulation::{
    ExecutionStrategy, SimulationReport, SyntheticCostModel, WorkloadPattern,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderCostSweepPoint {
    pub multiplier: f64,
    pub direct_cost: f64,
    pub reports: Vec<SimulationReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderCostSweepProfile {
    pub label: String,
    pub request_count: usize,
    pub points: Vec<ProviderCostSweepPoint>,
    pub break_even_by_strategy: Vec<(ExecutionStrategy, Option<f64>)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderBreakEvenStudyReport {
    pub workload: WorkloadPattern,
    pub seed: u64,
    pub base_cost_model: SyntheticCostModel,
    pub provider_cost_multipliers: Vec<f64>,
    pub profiles: Vec<ProviderCostSweepProfile>,
}
