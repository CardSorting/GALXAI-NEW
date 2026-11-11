// [LAYER: DOMAIN]
//! Pure input configuration for one deterministic mechanism experiment.

use serde::{Deserialize, Serialize};

use crate::domain::simulation::{
    FaultInjectionConfig, ResourceLimits, SyntheticCostModel, WorkloadPattern,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MechanismAttributionConfig {
    pub scenario_label: String,
    pub workload: WorkloadPattern,
    pub seed: u64,
    pub request_count: usize,
    pub cost_model: SyntheticCostModel,
    pub resource_limits: ResourceLimits,
    pub fault_config: FaultInjectionConfig,
}

impl Default for MechanismAttributionConfig {
    fn default() -> Self {
        Self {
            scenario_label: "baseline".to_string(),
            workload: WorkloadPattern::Mixed,
            seed: 42,
            request_count: 100,
            cost_model: SyntheticCostModel::balanced(),
            resource_limits: ResourceLimits::default(),
            fault_config: FaultInjectionConfig::default(),
        }
    }
}
