// [LAYER: DOMAIN]
//! Explainable evidence and outcome for a composition decision.

use serde::{Deserialize, Serialize};

use crate::domain::predictive::OptimizationMechanism;
use crate::domain::simulation::ExecutionStrategy;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CompositionEvidence {
    pub observation_count: usize,
    pub key_reuse_rate: f64,
    pub concurrent_duplicate_rate: f64,
    pub payload_reuse_rate: f64,
    pub hot_key_share: f64,
    pub tenant_concentration: f64,
    pub mean_payload_bytes: f64,
    pub volatility_rate: f64,
    pub memory_pressure_ratio: f64,
    pub queue_depth: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompositionDecisionRecord {
    pub decision_index: usize,
    pub request_start_index: usize,
    pub request_end_index: usize,
    pub selected_strategy: ExecutionStrategy,
    pub selected_mechanisms: Vec<OptimizationMechanism>,
    pub evidence: CompositionEvidence,
    pub expected_net_benefit: f64,
    pub actual_net_benefit: f64,
    pub decision_cost: f64,
    pub explanation: String,
}
