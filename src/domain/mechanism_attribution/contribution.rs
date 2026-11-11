// [LAYER: DOMAIN]
//! Single-mechanism attribution result.

use serde::{Deserialize, Serialize};

use crate::domain::predictive::OptimizationMechanism;
use crate::domain::simulation::ExecutionStrategy;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MechanismContribution {
    pub mechanism: OptimizationMechanism,
    pub standalone_strategy: ExecutionStrategy,
    pub total_cost: f64,
    pub net_savings_vs_direct: f64,
    pub beneficial: bool,
}
