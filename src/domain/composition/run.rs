// [LAYER: DOMAIN]
//! Aggregate outcomes and transition measures for one composition policy.

use serde::{Deserialize, Serialize};

use crate::domain::simulation::{ExecutionStrategy, SimulationReport};

use super::{CompositionDecisionRecord, CompositionPolicy};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CompositionTransitionMetrics {
    pub detection_delay_requests: usize,
    pub adaptation_delay_requests: usize,
    pub cost_before_adaptation: f64,
    pub missed_optimization_cost: f64,
    pub unnecessary_optimization_cost: f64,
    pub policy_changes: usize,
    pub time_in_suboptimal_config_ticks: u64,
    pub recovery_time_requests: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompositionPolicyRunReport {
    pub policy: CompositionPolicy,
    pub selected_static_strategy: Option<ExecutionStrategy>,
    pub direct_cost: f64,
    pub total_cost: f64,
    pub net_savings: f64,
    pub decision_cost: f64,
    pub decisions: Vec<CompositionDecisionRecord>,
    pub segment_reports: Vec<SimulationReport>,
    pub transition_metrics: Option<CompositionTransitionMetrics>,
}
