// [LAYER: DOMAIN]
//! Pairwise, triple, and aggregate interaction results.

use serde::{Deserialize, Serialize};

use crate::domain::predictive::OptimizationMechanism;
use crate::domain::simulation::ExecutionStrategy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InteractionKind {
    Additive,
    Synergistic,
    Antagonistic,
    Counterproductive,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MechanismInteractionEffect {
    pub mechanisms: Vec<OptimizationMechanism>,
    pub combined_strategy: ExecutionStrategy,
    /// Positive values mean combined savings exceed the additive standalone estimate.
    pub interaction_effect: f64,
    pub combined_cost: f64,
    pub direct_cost: f64,
    pub kind: InteractionKind,
}
