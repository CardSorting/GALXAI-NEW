// [LAYER: DOMAIN]
//! Submodule 6 of `simulation` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::simulation::part1::*;
use crate::domain::simulation::part2::*;
use crate::domain::simulation::part3::*;
use crate::domain::simulation::part4::*;
use crate::domain::simulation::part5::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Configuration for systematic parameter sensitivity analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivitySweepConfig {
    pub parameter_name: String,
    pub values: Vec<f64>,
    pub base_workload: WorkloadPattern,
    pub base_strategy: ExecutionStrategy,
    pub seed: u64,
    pub request_count: usize,
}

/// Output data point for sensitivity curve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivityDataPoint {
    pub parameter_value: f64,
    pub total_cost: f64,
    pub net_savings: f64,
    pub p95_latency: u64,
    pub peak_memory_kb: u64,
    pub reuse_rate: f64,
}

/// Complete parameter sensitivity sweep report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivitySweepReport {
    pub parameter_name: String,
    pub workload: WorkloadPattern,
    pub points: Vec<SensitivityDataPoint>,
    pub break_even_threshold: Option<f64>,
    pub optimal_range: (f64, f64),
}
