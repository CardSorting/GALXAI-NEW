// [LAYER: CORE]
//! Comparative strategy and transition experiment orchestration.

use crate::core::simulation::engine::SimulationEngine;
use crate::core::simulation::workload::WorkloadGenerator;
use crate::core::simulation::workload_transition::TransitionWorkloadGenerator;
use crate::domain::predictive::{
    HysteresisConfig, PredictiveComparativeReport, TransitionScenario,
};
use crate::domain::simulation::{
    ComparativeReport, ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SyntheticCostModel,
    WorkloadPattern,
};

impl SimulationEngine {
    /// Run the comprehensive Direct vs GALX comparative harness across all 6 strategies
    /// on the exact same generated workload and deterministic seed.
    pub fn run_comparative_experiment(
        workload: WorkloadPattern,
        seed: u64,
        request_count: usize,
        cost_model: &SyntheticCostModel,
    ) -> ComparativeReport {
        let strategies = [
            ExecutionStrategy::DirectExecution,
            ExecutionStrategy::JoyRideOnly,
            ExecutionStrategy::SingleFlightOnly,
            ExecutionStrategy::CasAndBuffering,
            ExecutionStrategy::FullGalx,
            ExecutionStrategy::AdaptiveGalx,
        ];

        // First execute Strategy A (DirectExecution) to establish baseline cost
        let direct_report = Self::run_experiment(
            "Baseline Direct Execution",
            ExecutionStrategy::DirectExecution,
            workload,
            seed,
            request_count,
            cost_model,
            ResourceLimits::default(),
            FaultInjectionConfig::default(),
            None,
        );

        let baseline_cost = direct_report.economics.total_synthetic_cost;
        let mut reports = Vec::with_capacity(strategies.len());
        reports.push(direct_report);

        // Execute remaining strategies against the exact baseline
        for &strat in &strategies[1..] {
            let report = Self::run_experiment(
                strat.name(),
                strat,
                workload,
                seed,
                request_count,
                cost_model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                Some(baseline_cost),
            );
            reports.push(report);
        }

        // Determine winners
        let lowest_cost_strategy = reports
            .iter()
            .min_by(|a, b| {
                a.economics
                    .total_synthetic_cost
                    .partial_cmp(&b.economics.total_synthetic_cost)
                    .unwrap()
            })
            .map(|r| r.strategy)
            .unwrap_or(ExecutionStrategy::FullGalx);

        let lowest_latency_strategy = reports
            .iter()
            .min_by_key(|r| r.performance.p95_latency_ticks)
            .map(|r| r.strategy)
            .unwrap_or(ExecutionStrategy::FullGalx);

        let highest_efficiency_ratio_strategy = reports
            .iter()
            .max_by(|a, b| {
                a.economics
                    .savings_ratio_pct
                    .partial_cmp(&b.economics.savings_ratio_pct)
                    .unwrap()
            })
            .map(|r| r.strategy)
            .unwrap_or(ExecutionStrategy::FullGalx);

        ComparativeReport {
            workload,
            seed,
            reports,
            lowest_cost_strategy,
            lowest_latency_strategy,
            highest_efficiency_ratio_strategy,
        }
    }

    /// Commission 8 Predictive Comparative Experiment evaluating the 6 core decision policies:
    /// Strategy A: Direct Execution
    /// Strategy B: Fixed Optimization (Full GALX)
    /// Strategy C: Existing Adaptive Heuristics (Commission 7)
    /// Strategy D: Predictive Economic Policy
    /// Strategy E: Predictive Policy with Hysteresis
    /// Strategy F: Oracle Upper Bound
    pub fn run_predictive_comparative_experiment(
        workload: WorkloadPattern,
        seed: u64,
        request_count: usize,
        cost_model: &SyntheticCostModel,
    ) -> PredictiveComparativeReport {
        Self::run_predictive_comparative_experiment_with_config(
            workload,
            seed,
            request_count,
            cost_model,
            HysteresisConfig::default(),
        )
    }

    pub fn run_predictive_comparative_experiment_with_config(
        workload: WorkloadPattern,
        seed: u64,
        request_count: usize,
        cost_model: &SyntheticCostModel,
        hysteresis_config: HysteresisConfig,
    ) -> PredictiveComparativeReport {
        let tenant_count = if matches!(workload, WorkloadPattern::MultiTenant) {
            5
        } else {
            1
        };
        let mut requests = WorkloadGenerator::generate(workload, request_count, seed, tenant_count);
        requests.sort_by_key(|r| r.arrival_tick);

        let strategies = [
            ExecutionStrategy::DirectExecution,
            ExecutionStrategy::FullGalx,
            ExecutionStrategy::AdaptiveGalx,
            ExecutionStrategy::PredictiveEconomic,
            ExecutionStrategy::PredictiveHysteresis,
            ExecutionStrategy::OracleUpperBound,
        ];

        // 1. Direct Execution establishes baseline cost
        let (direct_report, _) = Self::run_experiment_with_requests_config(
            "Baseline Direct Execution",
            ExecutionStrategy::DirectExecution,
            workload,
            seed,
            requests.clone(),
            cost_model,
            ResourceLimits::default(),
            FaultInjectionConfig::default(),
            None,
            None,
            hysteresis_config.clone(),
        );

        let baseline_cost = direct_report.economics.total_synthetic_cost;
        let mut reports = Vec::with_capacity(strategies.len());
        reports.push(direct_report);

        // 2. Execute remaining strategies against the exact baseline
        let mut transition_metrics = None;
        for &strat in &strategies[1..] {
            let (report, metrics) = Self::run_experiment_with_requests_config(
                strat.name(),
                strat,
                workload,
                seed,
                requests.clone(),
                cost_model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                Some(baseline_cost),
                None,
                hysteresis_config.clone(),
            );
            if strat == ExecutionStrategy::PredictiveHysteresis {
                transition_metrics = metrics;
            }
            reports.push(report);
        }

        let oracle_report = reports
            .iter()
            .find(|r| r.strategy == ExecutionStrategy::OracleUpperBound)
            .expect("Oracle report must be present");
        let oracle_cost = oracle_report.economics.total_synthetic_cost;

        let predictive_report = reports
            .iter()
            .find(|r| r.strategy == ExecutionStrategy::PredictiveEconomic)
            .expect("Predictive report must be present");
        let adaptive_report = reports
            .iter()
            .find(|r| r.strategy == ExecutionStrategy::AdaptiveGalx)
            .expect("Adaptive report must be present");
        let full_report = reports
            .iter()
            .find(|r| r.strategy == ExecutionStrategy::FullGalx)
            .expect("Full GALX report must be present");

        let oracle_gap_predictive_pct = if oracle_cost > 0.0 {
            ((predictive_report.economics.total_synthetic_cost - oracle_cost) / oracle_cost) * 100.0
        } else {
            0.0
        };

        let oracle_gap_heuristic_pct = if oracle_cost > 0.0 {
            ((adaptive_report.economics.total_synthetic_cost - oracle_cost) / oracle_cost) * 100.0
        } else {
            0.0
        };

        let oracle_gap_fixed_pct = if oracle_cost > 0.0 {
            ((full_report.economics.total_synthetic_cost - oracle_cost) / oracle_cost) * 100.0
        } else {
            0.0
        };

        let lowest_cost_strategy = reports
            .iter()
            .min_by(|a, b| {
                a.economics
                    .total_synthetic_cost
                    .partial_cmp(&b.economics.total_synthetic_cost)
                    .unwrap()
            })
            .map(|r| r.strategy)
            .unwrap_or(ExecutionStrategy::OracleUpperBound);

        let lowest_latency_strategy = reports
            .iter()
            .min_by_key(|r| r.performance.p95_latency_ticks)
            .map(|r| r.strategy)
            .unwrap_or(ExecutionStrategy::OracleUpperBound);

        let highest_efficiency_strategy = reports
            .iter()
            .max_by(|a, b| {
                a.economics
                    .savings_ratio_pct
                    .partial_cmp(&b.economics.savings_ratio_pct)
                    .unwrap()
            })
            .map(|r| r.strategy)
            .unwrap_or(ExecutionStrategy::OracleUpperBound);

        let hysteresis_report = reports
            .iter()
            .find(|r| r.strategy == ExecutionStrategy::PredictiveHysteresis)
            .expect("Hysteresis report must be present");
        let total_decision_overhead_cost = hysteresis_report.economics.decision_overhead_cost;

        PredictiveComparativeReport {
            workload,
            transition: None,
            seed,
            request_count: requests.len(),
            reports,
            lowest_cost_strategy,
            lowest_latency_strategy,
            highest_efficiency_strategy,
            oracle_cost,
            oracle_gap_predictive_pct,
            oracle_gap_heuristic_pct,
            oracle_gap_fixed_pct,
            total_decision_overhead_cost,
            transition_metrics,
        }
    }

    /// Run a deterministic workload transition experiment across all 6 strategies.
    pub fn run_transition_comparative_experiment(
        scenario: &TransitionScenario,
        cost_model: &SyntheticCostModel,
    ) -> PredictiveComparativeReport {
        Self::run_transition_comparative_experiment_with_config(
            scenario,
            cost_model,
            HysteresisConfig::default(),
        )
    }

    pub fn run_transition_comparative_experiment_with_config(
        scenario: &TransitionScenario,
        cost_model: &SyntheticCostModel,
        hysteresis_config: HysteresisConfig,
    ) -> PredictiveComparativeReport {
        let (requests, transition_start_tick, transition_start_req) =
            TransitionWorkloadGenerator::generate(scenario);

        let strategies = [
            ExecutionStrategy::DirectExecution,
            ExecutionStrategy::FullGalx,
            ExecutionStrategy::AdaptiveGalx,
            ExecutionStrategy::PredictiveEconomic,
            ExecutionStrategy::PredictiveHysteresis,
            ExecutionStrategy::OracleUpperBound,
        ];

        // 1. Direct Execution establishes baseline cost
        let (direct_report, _) = Self::run_experiment_with_requests_config(
            "Baseline Direct Execution",
            ExecutionStrategy::DirectExecution,
            scenario.phase1_workload,
            scenario.seed,
            requests.clone(),
            cost_model,
            ResourceLimits::default(),
            FaultInjectionConfig::default(),
            None,
            Some((scenario.kind, transition_start_tick, transition_start_req)),
            hysteresis_config.clone(),
        );

        let baseline_cost = direct_report.economics.total_synthetic_cost;
        let mut reports = Vec::with_capacity(strategies.len());
        reports.push(direct_report);

        // 2. Remaining strategies
        let mut transition_metrics = None;
        for &strat in &strategies[1..] {
            let (report, metrics) = Self::run_experiment_with_requests_config(
                strat.name(),
                strat,
                scenario.phase2_workload,
                scenario.seed,
                requests.clone(),
                cost_model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                Some(baseline_cost),
                Some((scenario.kind, transition_start_tick, transition_start_req)),
                hysteresis_config.clone(),
            );
            if strat == ExecutionStrategy::PredictiveHysteresis {
                transition_metrics = metrics;
            }
            reports.push(report);
        }

        let oracle_report = reports
            .iter()
            .find(|r| r.strategy == ExecutionStrategy::OracleUpperBound)
            .expect("Oracle report must be present");
        let oracle_cost = oracle_report.economics.total_synthetic_cost;

        let predictive_report = reports
            .iter()
            .find(|r| r.strategy == ExecutionStrategy::PredictiveEconomic)
            .expect("Predictive report must be present");
        let adaptive_report = reports
            .iter()
            .find(|r| r.strategy == ExecutionStrategy::AdaptiveGalx)
            .expect("Adaptive report must be present");
        let full_report = reports
            .iter()
            .find(|r| r.strategy == ExecutionStrategy::FullGalx)
            .expect("Full GALX report must be present");

        let oracle_gap_predictive_pct = if oracle_cost > 0.0 {
            ((predictive_report.economics.total_synthetic_cost - oracle_cost) / oracle_cost) * 100.0
        } else {
            0.0
        };

        let oracle_gap_heuristic_pct = if oracle_cost > 0.0 {
            ((adaptive_report.economics.total_synthetic_cost - oracle_cost) / oracle_cost) * 100.0
        } else {
            0.0
        };

        let oracle_gap_fixed_pct = if oracle_cost > 0.0 {
            ((full_report.economics.total_synthetic_cost - oracle_cost) / oracle_cost) * 100.0
        } else {
            0.0
        };

        let lowest_cost_strategy = reports
            .iter()
            .min_by(|a, b| {
                a.economics
                    .total_synthetic_cost
                    .partial_cmp(&b.economics.total_synthetic_cost)
                    .unwrap()
            })
            .map(|r| r.strategy)
            .unwrap_or(ExecutionStrategy::OracleUpperBound);

        let lowest_latency_strategy = reports
            .iter()
            .min_by_key(|r| r.performance.p95_latency_ticks)
            .map(|r| r.strategy)
            .unwrap_or(ExecutionStrategy::OracleUpperBound);

        let highest_efficiency_strategy = reports
            .iter()
            .max_by(|a, b| {
                a.economics
                    .savings_ratio_pct
                    .partial_cmp(&b.economics.savings_ratio_pct)
                    .unwrap()
            })
            .map(|r| r.strategy)
            .unwrap_or(ExecutionStrategy::OracleUpperBound);

        let hysteresis_report = reports
            .iter()
            .find(|r| r.strategy == ExecutionStrategy::PredictiveHysteresis)
            .expect("Hysteresis report must be present");
        let total_decision_overhead_cost = hysteresis_report.economics.decision_overhead_cost;

        PredictiveComparativeReport {
            workload: scenario.phase1_workload,
            transition: Some(scenario.kind),
            seed: scenario.seed,
            request_count: requests.len(),
            reports,
            lowest_cost_strategy,
            lowest_latency_strategy,
            highest_efficiency_strategy,
            oracle_cost,
            oracle_gap_predictive_pct,
            oracle_gap_heuristic_pct,
            oracle_gap_fixed_pct,
            total_decision_overhead_cost,
            transition_metrics,
        }
    }
}
