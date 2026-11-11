// [LAYER: DOMAIN]
//! Workload matrix and complete ablation report.

use serde::{Deserialize, Serialize};

use crate::domain::simulation::{CostProfileKind, SimulationReport};

use super::{MechanismContribution, MechanismInteractionEffect};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MechanismAttributionReport {
    pub config: super::MechanismAttributionConfig,
    pub direct_cost: f64,
    pub contributions: Vec<MechanismContribution>,
    pub interactions: Vec<MechanismInteractionEffect>,
    pub reports: Vec<SimulationReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MechanismAttributionMatrix {
    pub cost_profile: CostProfileKind,
    pub seed: u64,
    pub request_count: usize,
    pub experiments: Vec<MechanismAttributionReport>,
}
