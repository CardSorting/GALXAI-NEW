// [LAYER: DOMAIN]
//! Submodule 4 of `simulation` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::simulation::part1::*;
use crate::domain::simulation::part2::*;
use crate::domain::simulation::part3::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Request-level execution outcomes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionAccounting {
    pub total_requests: usize,
    pub succeeded_requests: usize,
    pub failed_requests: usize,
    pub reused_requests: usize,
    pub single_flight_joined_requests: usize,
    pub direct_executed_requests: usize,
    pub bypassed_requests: usize,
    pub recovered_requests: usize,
    pub duplicate_executions: usize,
    pub reconciliations: usize,
}

/// Performance and latency metrics measured in simulated discrete ticks.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PerformanceAccounting {
    pub p50_latency_ticks: u64,
    pub p95_latency_ticks: u64,
    pub p99_latency_ticks: u64,
    pub mean_latency_ticks: f64,
    pub throughput_per_100_ticks: f64,
    pub queueing_delay_p95_ticks: u64,
    pub total_simulated_ticks: u64,
    pub resource_contention_events: u64,
}

/// Economic evaluation and net synthetic savings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EconomicAccounting {
    pub profile_kind: CostProfileKind,
    pub total_synthetic_cost: f64,
    pub gross_avoided_cost: f64,
    pub deferred_cost: f64,
    pub additional_optimization_cost: f64,
    /// Synthetic cost of statistical observation and predictive policy evaluation.
    pub decision_overhead_cost: f64,
    pub net_synthetic_savings: f64,
    pub savings_ratio_pct: f64,
    pub break_even_achieved: bool,
}
