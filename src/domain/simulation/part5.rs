// [LAYER: DOMAIN]
//! Submodule 5 of `simulation` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::simulation::part1::*;
use crate::domain::simulation::part2::*;
use crate::domain::simulation::part3::*;
use crate::domain::simulation::part4::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Synthetic cost allocated to each resource dimension for one report.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CostBreakdown {
    pub provider: f64,
    pub database_reads: f64,
    pub database_writes: f64,
    pub database_commits: f64,
    pub storage_reads: f64,
    pub storage_writes: f64,
    pub network_ingress: f64,
    pub network_egress: f64,
    pub serialization: f64,
    pub cpu_consumption: f64,
    pub hashing: f64,
    pub cache_lookup: f64,
    pub cache_validation: f64,
    pub cache_maintenance: f64,
    pub cas_metadata: f64,
    pub failure_recovery: f64,
    pub memory_retention: f64,
    pub queue_and_coordination: f64,
    pub buffering_deferred: f64,
    pub decision_overhead: f64,
}

impl CostBreakdown {
    pub fn total(&self) -> f64 {
        self.provider
            + self.database_reads
            + self.database_writes
            + self.database_commits
            + self.storage_reads
            + self.storage_writes
            + self.network_ingress
            + self.network_egress
            + self.serialization
            + self.cpu_consumption
            + self.hashing
            + self.cache_lookup
            + self.cache_validation
            + self.cache_maintenance
            + self.cas_metadata
            + self.failure_recovery
            + self.memory_retention
            + self.queue_and_coordination
            + self.buffering_deferred
            + self.decision_overhead
    }
}

/// Comprehensive structured experiment report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimulationReport {
    pub scenario_name: String,
    pub strategy: ExecutionStrategy,
    pub workload: WorkloadPattern,
    pub seed: u64,
    pub request_count: usize,
    pub operations: OperationAccounting,
    pub resources: ResourceAccounting,
    pub executions: ExecutionAccounting,
    pub performance: PerformanceAccounting,
    pub economics: EconomicAccounting,
    pub cost_breakdown: CostBreakdown,
    pub decision_overhead: crate::domain::predictive::DecisionOverheadAccounting,
    /// Last bounded-window classification, when a predictive strategy was run.
    pub workload_classification: Option<crate::domain::predictive::ProbabilisticClassification>,
    /// Explainable mechanism decisions made by predictive strategies.
    pub decision_trace: Vec<crate::domain::predictive::MechanismPrediction>,
    /// Event-level records; aggregate resource totals remain in `resources`.
    #[serde(default)]
    pub causal_trace: Vec<crate::domain::causal_trace::CausalTraceRecord>,
}

/// Comparative report evaluating multiple strategies on equivalent workloads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComparativeReport {
    pub workload: WorkloadPattern,
    pub seed: u64,
    pub reports: Vec<SimulationReport>,
    pub lowest_cost_strategy: ExecutionStrategy,
    pub lowest_latency_strategy: ExecutionStrategy,
    pub highest_efficiency_ratio_strategy: ExecutionStrategy,
}
