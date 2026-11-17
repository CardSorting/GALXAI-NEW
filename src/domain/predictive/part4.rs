// [LAYER: DOMAIN]
//! Submodule 4 of `predictive` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::predictive::part1::*;
use crate::domain::predictive::part2::*;
use crate::domain::predictive::part3::*;
use crate::domain::simulation::{
    ExecutionStrategy, SimulationReport, SyntheticCostModel, WorkloadPattern,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Configuration for hysteresis and policy stability control.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HysteresisConfig {
    /// Bounded sliding observation window size (in requests).
    pub observation_window_size: usize,
    /// Minimum classifier confidence required to justify a policy transition [0.0, 1.0].
    pub confidence_threshold: f64,
    /// Minimum simulated ticks that must elapse between major policy switches (cooldown).
    pub cooldown_ticks: u64,
    /// Minimum expected net economic gain hurdle required to switch policies (switching cost).
    pub switching_cost_hurdle: f64,
    /// Statistical distance threshold that triggers a workload drift alert [0.0, 1.0].
    pub drift_threshold: f64,
}

impl Default for HysteresisConfig {
    fn default() -> Self {
        Self {
            observation_window_size: 25,
            confidence_threshold: 0.70,
            cooldown_ticks: 40,
            switching_cost_hurdle: 15.0,
            drift_threshold: 0.35,
        }
    }
}

/// Comparative report evaluating Commission 8's 6 strategies against equivalent workloads or transitions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PredictiveComparativeReport {
    pub workload: WorkloadPattern,
    pub transition: Option<TransitionKind>,
    pub seed: u64,
    pub request_count: usize,
    pub reports: Vec<SimulationReport>,
    pub lowest_cost_strategy: ExecutionStrategy,
    pub lowest_latency_strategy: ExecutionStrategy,
    pub highest_efficiency_strategy: ExecutionStrategy,
    /// Net synthetic cost of the synthetic clairvoyant Oracle Upper Bound.
    pub oracle_cost: f64,
    /// Percentage efficiency gap between Predictive Policy and Oracle Upper Bound: ((Cost - Oracle) / Oracle) * 100%.
    pub oracle_gap_predictive_pct: f64,
    /// Percentage efficiency gap between Commission 7 Adaptive Heuristics and Oracle Upper Bound.
    pub oracle_gap_heuristic_pct: f64,
    /// Percentage efficiency gap between Fixed Optimization (Full GALX) and Oracle Upper Bound.
    pub oracle_gap_fixed_pct: f64,
    /// Total decision-making and observation overhead cost in synthetic units.
    pub total_decision_overhead_cost: f64,
    /// Transition and adaptation performance metrics (populated for transition scenarios).
    pub transition_metrics: Option<TransitionMetrics>,
}
