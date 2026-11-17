// [LAYER: CORE]
//! Public simulation runner entry points.

use crate::core::simulation::engine::SimulationEngine;
use crate::core::simulation::workload::WorkloadGenerator;
use crate::domain::predictive::{HysteresisConfig, TransitionKind, TransitionMetrics};
use crate::domain::simulation::{
    ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationReport, SyntheticCostModel,
    WorkloadPattern,
};

impl SimulationEngine {
    /// Run an isolated simulation experiment for a specific strategy and workload.
    #[allow(clippy::too_many_arguments)]
    pub fn run_experiment(
        scenario_name: &str,
        strategy: ExecutionStrategy,
        workload: WorkloadPattern,
        seed: u64,
        request_count: usize,
        cost_model: &SyntheticCostModel,
        resource_limits: ResourceLimits,
        fault_config: FaultInjectionConfig,
        baseline_cost: Option<f64>,
    ) -> SimulationReport {
        let tenant_count = if matches!(workload, WorkloadPattern::MultiTenant) {
            5
        } else {
            1
        };
        let mut requests = WorkloadGenerator::generate(workload, request_count, seed, tenant_count);
        // Ensure deterministic arrival ordering
        requests.sort_by_key(|r| r.arrival_tick);

        Self::run_experiment_with_requests(
            scenario_name,
            strategy,
            workload,
            seed,
            requests,
            cost_model,
            resource_limits,
            fault_config,
            baseline_cost,
            None,
        )
        .0
    }

    /// Run simulation on an explicitly provided sequence of synthetic requests,
    /// optionally tracking workload transition dynamics.
    #[allow(clippy::too_many_arguments)]
    pub fn run_experiment_with_requests(
        scenario_name: &str,
        strategy: ExecutionStrategy,
        workload: WorkloadPattern,
        seed: u64,
        requests: Vec<crate::domain::simulation::SyntheticRequest>,
        cost_model: &SyntheticCostModel,
        resource_limits: ResourceLimits,
        fault_config: FaultInjectionConfig,
        baseline_cost: Option<f64>,
        transition_info: Option<(TransitionKind, u64, usize)>,
    ) -> (SimulationReport, Option<TransitionMetrics>) {
        Self::run_experiment_with_requests_config(
            scenario_name,
            strategy,
            workload,
            seed,
            requests,
            cost_model,
            resource_limits,
            fault_config,
            baseline_cost,
            transition_info,
            HysteresisConfig::default(),
        )
    }
}
