// [LAYER: DOMAIN]
//! Submodule 1 of `predictive` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::simulation::{
    ExecutionStrategy, SimulationReport, SyntheticCostModel, WorkloadPattern,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Optimization mechanisms that can be admitted or bypassed independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationMechanism {
    JoyRide,
    SingleFlight,
    WriteBuffering,
    CasDeduplication,
    FullGalx,
}

impl OptimizationMechanism {
    pub fn name(&self) -> &'static str {
        match self {
            Self::JoyRide => "JoyRide Execution Caching",
            Self::SingleFlight => "Single-Flight Request Coordination",
            Self::WriteBuffering => "BroccoliDB Write Buffering & Coalescing",
            Self::CasDeduplication => "CAS Deduplication & Object Storage",
            Self::FullGalx => "Full GALX Combined Optimization",
        }
    }
}

/// Dynamic admission decision for an individual optimization mechanism.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationAdmissionDecision {
    /// Optimization is admitted and actively applied.
    Enabled,
    /// Optimization is deliberately bypassed; request executes directly.
    Disabled,
    /// Conditionally admitted for a bounded observation/exploration window.
    Probe,
}

/// Explainable economic prediction for an individual optimization mechanism.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MechanismPrediction {
    pub mechanism: OptimizationMechanism,
    pub decision: OptimizationAdmissionDecision,
    pub expected_avoided_cost: f64,
    pub expected_overhead_cost: f64,
    pub expected_decision_cost: f64,
    pub expected_net_value: f64,
    pub confidence: f64,
    pub explanation: String,
}
