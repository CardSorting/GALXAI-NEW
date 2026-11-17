// [LAYER: DOMAIN]
//! Submodule 3 of `predictive` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::predictive::part1::*;
use crate::domain::simulation::{
    ExecutionStrategy, SimulationReport, SyntheticCostModel, WorkloadPattern,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Deterministic workload transition scenarios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    /// Highly repetitive access abruptly changes to uniform random access.
    RepetitiveToUniform,
    /// Uniform access develops strong repetition.
    UniformToRepetitive,
    /// Zipfian skew collapses into high-churn unique keys.
    ZipfianToHighChurn,
    /// High-churn access develops a Zipfian head.
    HighChurnToZipfian,
    /// Clustered bursty arrivals transition to steady-state uniform Poisson arrivals.
    BurstyToSteady,
    /// Steady arrivals develop clustered bursts.
    SteadyToBursty,
    /// Concurrent hot keys cool down into cold uniform traffic.
    HotKeysToCold,
    /// Cold uniform traffic suddenly develops concurrent hot keys.
    ColdToHotKeys,
    /// One-tenant access expands into multi-tenant traffic.
    SingleTenantToMultiTenant,
    /// Request share shifts from a repetitive tenant to a high-churn tenant.
    TenantDominanceShift,
    /// Small payload traffic transitions to large payloads.
    SmallToLargePayload,
    /// Multi-tenant shift: Tenant A distribution changes while Tenant B remains stable.
    MultiTenantDrift,
    /// Adversarial oscillation: Rapid alternating between high-churn and repetitive patterns.
    AdversarialOscillation,
}

impl TransitionKind {
    pub fn name(&self) -> &'static str {
        match self {
            Self::RepetitiveToUniform => "Repetitive -> Uniform Random",
            Self::UniformToRepetitive => "Uniform Random -> Repetitive",
            Self::ZipfianToHighChurn => "Zipfian -> High Churn",
            Self::HighChurnToZipfian => "High Churn -> Zipfian",
            Self::BurstyToSteady => "Bursty -> Steady State",
            Self::SteadyToBursty => "Steady State -> Bursty",
            Self::HotKeysToCold => "Hot Keys -> Cold",
            Self::ColdToHotKeys => "Low Concurrency -> Concurrent Hot Keys",
            Self::SingleTenantToMultiTenant => "Single Tenant -> Multi-Tenant",
            Self::TenantDominanceShift => "Dominant Tenant -> Changing Concentration",
            Self::SmallToLargePayload => "Small Payload -> Large Payload",
            Self::MultiTenantDrift => "Multi-Tenant Skew Drift",
            Self::AdversarialOscillation => "Adversarial Oscillation",
        }
    }
}

/// Configuration defining a deterministic workload transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransitionScenario {
    pub kind: TransitionKind,
    pub phase1_workload: WorkloadPattern,
    pub phase1_requests: usize,
    pub phase2_workload: WorkloadPattern,
    pub phase2_requests: usize,
    /// Number of requests over which phase 2 is gradually blended in (0 = abrupt step).
    pub transition_window_requests: usize,
    pub seed: u64,
}

/// Empirical metrics measuring adaptation responsiveness and stability across a workload transition.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TransitionMetrics {
    pub transition_kind: Option<TransitionKind>,
    pub transition_start_tick: u64,
    pub transition_start_request: usize,
    /// Latency in simulated discrete ticks until the drift detector declared a distribution shift.
    pub detection_latency_ticks: u64,
    /// Latency in requests until the drift detector declared a distribution shift.
    pub detection_latency_requests: usize,
    /// Latency in simulated discrete ticks until the policy changed its admission decisions.
    pub adaptation_latency_ticks: u64,
    /// Latency in requests until the policy changed its admission decisions.
    pub adaptation_latency_requests: usize,
    /// Duration in ticks spent running optimizations whose actual net value was negative post-transition.
    pub unnecessary_optimization_ticks: u64,
    /// Duration in ticks spent running direct execution when optimizations would have had positive net value.
    pub missed_optimization_ticks: u64,
    /// Number of rapid back-and-forth policy state switches (flapping/oscillation).
    pub policy_oscillations: usize,
    /// Classification accuracy percentage over post-transition observation windows [0.0, 100.0].
    pub classification_accuracy_pct: f64,
    /// Total ticks required for policy to settle into a stable optimal state post-transition.
    pub recovery_ticks: u64,
}
