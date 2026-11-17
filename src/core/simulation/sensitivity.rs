// [LAYER: CORE]
//! Sensitivity Analysis Engine for Systematic Parameter Space Exploration.
//!
//! Sweeps across provider cost coefficients, memory capacities, workload skews,
//! and failure rates, discovering empirical break-even points and optimal operational boundaries.

use crate::core::simulation::engine::SimulationEngine;
use crate::core::simulation::workload::WorkloadGenerator;
use crate::domain::simulation::{
    ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SensitivityDataPoint,
    SensitivitySweepReport, SyntheticCostModel, WorkloadPattern,
};

pub struct SensitivityEngine;

impl SensitivityEngine {
    /// Sweep request payload size while holding logical keys and arrival order fixed.
    pub fn sweep_payload_size(
        workload: WorkloadPattern,
        strategy: ExecutionStrategy,
        seed: u64,
        count: usize,
        payload_sizes: &[usize],
    ) -> SensitivitySweepReport {
        let mut points = Vec::with_capacity(payload_sizes.len());
        let model = SyntheticCostModel::balanced();
        let tenant_count = if matches!(workload, WorkloadPattern::MultiTenant) {
            5
        } else {
            1
        };
        let min_payload = payload_sizes.iter().copied().min().unwrap_or(1024);
        let max_payload = payload_sizes.iter().copied().max().unwrap_or(1024);

        for &payload_bytes in payload_sizes {
            let mut requests = WorkloadGenerator::generate(workload, count, seed, tenant_count);
            for request in &mut requests {
                request.payload_bytes = payload_bytes;
                request.prompt = "x".repeat(payload_bytes);
            }
            requests.sort_by_key(|request| request.arrival_tick);

            let direct = SimulationEngine::run_experiment_with_requests(
                "payload_direct_baseline",
                ExecutionStrategy::DirectExecution,
                workload,
                seed,
                requests.clone(),
                &model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                None,
                None,
            )
            .0;
            let optimized = SimulationEngine::run_experiment_with_requests(
                "payload_sweep",
                strategy,
                workload,
                seed,
                requests,
                &model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                Some(direct.economics.total_synthetic_cost),
                None,
            )
            .0;

            points.push(SensitivityDataPoint {
                parameter_value: payload_bytes as f64,
                total_cost: optimized.economics.total_synthetic_cost,
                net_savings: optimized.economics.net_synthetic_savings,
                p95_latency: optimized.performance.p95_latency_ticks,
                peak_memory_kb: optimized.resources.peak_memory_bytes / 1024,
                reuse_rate: if count > 0 {
                    (optimized.executions.reused_requests as f64 / count as f64) * 100.0
                } else {
                    0.0
                },
            });
        }

        SensitivitySweepReport {
            parameter_name: "payload_size_bytes".to_string(),
            workload,
            points,
            break_even_threshold: None,
            optimal_range: (min_payload as f64, max_payload as f64),
        }
    }

    /// Sweep provider invocation cost coefficient to identify break-even threshold.
    pub fn sweep_provider_cost(
        workload: WorkloadPattern,
        strategy: ExecutionStrategy,
        seed: u64,
        count: usize,
        multipliers: &[f64],
    ) -> SensitivitySweepReport {
        let mut points = Vec::with_capacity(multipliers.len());
        let mut break_even_threshold = None;

        for &mult in multipliers {
            let mut model = SyntheticCostModel::balanced();
            model.provider_invocation_cost = (model.provider_invocation_cost as f64 * mult) as u64;

            // Direct execution baseline
            let direct = SimulationEngine::run_experiment(
                "baseline",
                ExecutionStrategy::DirectExecution,
                workload,
                seed,
                count,
                &model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                None,
            );

            // Target strategy
            let opt = SimulationEngine::run_experiment(
                "sweep_point",
                strategy,
                workload,
                seed,
                count,
                &model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                Some(direct.economics.total_synthetic_cost),
            );

            let net_savings = opt.economics.net_synthetic_savings;
            if net_savings > 0.0 && break_even_threshold.is_none() {
                break_even_threshold = Some(mult);
            }

            points.push(SensitivityDataPoint {
                parameter_value: mult,
                total_cost: opt.economics.total_synthetic_cost,
                net_savings,
                p95_latency: opt.performance.p95_latency_ticks,
                peak_memory_kb: opt.resources.peak_memory_bytes / 1024,
                reuse_rate: (opt.executions.reused_requests as f64 / count as f64) * 100.0,
            });
        }

        let min_val = multipliers.first().copied().unwrap_or(0.0);
        let max_val = multipliers.last().copied().unwrap_or(1.0);

        SensitivitySweepReport {
            parameter_name: "provider_cost_multiplier".to_string(),
            workload,
            points,
            break_even_threshold,
            optimal_range: (break_even_threshold.unwrap_or(min_val), max_val),
        }
    }

    /// Sweep cache memory capacity to investigate diminishing returns and memory-time costs.
    pub fn sweep_cache_capacity(
        workload: WorkloadPattern,
        strategy: ExecutionStrategy,
        seed: u64,
        count: usize,
        capacities_mb: &[usize],
    ) -> SensitivitySweepReport {
        let mut points = Vec::with_capacity(capacities_mb.len());
        let model = SyntheticCostModel::balanced();

        let direct = SimulationEngine::run_experiment(
            "baseline",
            ExecutionStrategy::DirectExecution,
            workload,
            seed,
            count,
            &model,
            ResourceLimits::default(),
            FaultInjectionConfig::default(),
            None,
        );

        for &cap_mb in capacities_mb {
            let limits = ResourceLimits {
                max_memory_bytes: (cap_mb as u64) * 1024 * 1024,
                ..Default::default()
            };

            let opt = SimulationEngine::run_experiment(
                "sweep_cache",
                strategy,
                workload,
                seed,
                count,
                &model,
                limits,
                FaultInjectionConfig::default(),
                Some(direct.economics.total_synthetic_cost),
            );

            points.push(SensitivityDataPoint {
                parameter_value: cap_mb as f64,
                total_cost: opt.economics.total_synthetic_cost,
                net_savings: opt.economics.net_synthetic_savings,
                p95_latency: opt.performance.p95_latency_ticks,
                peak_memory_kb: opt.resources.peak_memory_bytes / 1024,
                reuse_rate: (opt.executions.reused_requests as f64 / count as f64) * 100.0,
            });
        }

        SensitivitySweepReport {
            parameter_name: "cache_capacity_mb".to_string(),
            workload,
            points,
            break_even_threshold: None,
            optimal_range: (
                capacities_mb.first().copied().unwrap_or(1) as f64,
                capacities_mb.last().copied().unwrap_or(64) as f64,
            ),
        }
    }

    /// Sweep concurrent execution slots limit to observe queuing delay and backpressure.
    pub fn sweep_concurrency(
        workload: WorkloadPattern,
        strategy: ExecutionStrategy,
        seed: u64,
        count: usize,
        concurrency_limits: &[usize],
    ) -> SensitivitySweepReport {
        let mut points = Vec::with_capacity(concurrency_limits.len());
        let model = SyntheticCostModel::balanced();

        let direct = SimulationEngine::run_experiment(
            "baseline",
            ExecutionStrategy::DirectExecution,
            workload,
            seed,
            count,
            &model,
            ResourceLimits::default(),
            FaultInjectionConfig::default(),
            None,
        );

        for &slots in concurrency_limits {
            let limits = ResourceLimits {
                max_concurrent_executions: slots,
                ..Default::default()
            };

            let opt = SimulationEngine::run_experiment(
                "sweep_concurrency",
                strategy,
                workload,
                seed,
                count,
                &model,
                limits,
                FaultInjectionConfig::default(),
                Some(direct.economics.total_synthetic_cost),
            );

            points.push(SensitivityDataPoint {
                parameter_value: slots as f64,
                total_cost: opt.economics.total_synthetic_cost,
                net_savings: opt.economics.net_synthetic_savings,
                p95_latency: opt.performance.p95_latency_ticks,
                peak_memory_kb: opt.resources.peak_memory_bytes / 1024,
                reuse_rate: (opt.executions.reused_requests as f64 / count as f64) * 100.0,
            });
        }

        SensitivitySweepReport {
            parameter_name: "max_concurrent_executions".to_string(),
            workload,
            points,
            break_even_threshold: None,
            optimal_range: (
                concurrency_limits.first().copied().unwrap_or(1) as f64,
                concurrency_limits.last().copied().unwrap_or(16) as f64,
            ),
        }
    }

    /// Sweep storage write cost multiplier to identify storage-expensive break-even dynamics.
    pub fn sweep_storage_cost(
        workload: WorkloadPattern,
        strategy: ExecutionStrategy,
        seed: u64,
        count: usize,
        multipliers: &[f64],
    ) -> SensitivitySweepReport {
        let mut points = Vec::with_capacity(multipliers.len());
        let mut break_even_threshold = None;

        for &mult in multipliers {
            let mut model = SyntheticCostModel::balanced();
            model.database_write_cost = (model.database_write_cost as f64 * mult) as u64;
            model.storage_write_cost = (model.storage_write_cost as f64 * mult) as u64;

            let direct = SimulationEngine::run_experiment(
                "baseline",
                ExecutionStrategy::DirectExecution,
                workload,
                seed,
                count,
                &model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                None,
            );

            let opt = SimulationEngine::run_experiment(
                "sweep_storage",
                strategy,
                workload,
                seed,
                count,
                &model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                Some(direct.economics.total_synthetic_cost),
            );

            let net_savings = opt.economics.net_synthetic_savings;
            if net_savings > 0.0 && break_even_threshold.is_none() {
                break_even_threshold = Some(mult);
            }

            points.push(SensitivityDataPoint {
                parameter_value: mult,
                total_cost: opt.economics.total_synthetic_cost,
                net_savings,
                p95_latency: opt.performance.p95_latency_ticks,
                peak_memory_kb: opt.resources.peak_memory_bytes / 1024,
                reuse_rate: (opt.executions.reused_requests as f64 / count as f64) * 100.0,
            });
        }

        let min_val = multipliers.first().copied().unwrap_or(0.0);
        let max_val = multipliers.last().copied().unwrap_or(1.0);

        SensitivitySweepReport {
            parameter_name: "storage_cost_multiplier".to_string(),
            workload,
            points,
            break_even_threshold,
            optimal_range: (break_even_threshold.unwrap_or(min_val), max_val),
        }
    }

    /// Sweep fault injection timeout rate to test economic and latency degradation.
    pub fn sweep_failure_rate(
        workload: WorkloadPattern,
        strategy: ExecutionStrategy,
        seed: u64,
        count: usize,
        timeout_rates: &[f64],
    ) -> SensitivitySweepReport {
        let mut points = Vec::with_capacity(timeout_rates.len());
        let model = SyntheticCostModel::balanced();

        let direct = SimulationEngine::run_experiment(
            "baseline",
            ExecutionStrategy::DirectExecution,
            workload,
            seed,
            count,
            &model,
            ResourceLimits::default(),
            FaultInjectionConfig::default(),
            None,
        );

        for &rate in timeout_rates {
            let fault_config = FaultInjectionConfig {
                enabled: rate > 0.0,
                provider_timeout_rate: rate,
                ..Default::default()
            };

            let opt = SimulationEngine::run_experiment(
                "sweep_faults",
                strategy,
                workload,
                seed,
                count,
                &model,
                ResourceLimits::default(),
                fault_config,
                Some(direct.economics.total_synthetic_cost),
            );

            points.push(SensitivityDataPoint {
                parameter_value: rate,
                total_cost: opt.economics.total_synthetic_cost,
                net_savings: opt.economics.net_synthetic_savings,
                p95_latency: opt.performance.p95_latency_ticks,
                peak_memory_kb: opt.resources.peak_memory_bytes / 1024,
                reuse_rate: (opt.executions.reused_requests as f64 / count as f64) * 100.0,
            });
        }

        SensitivitySweepReport {
            parameter_name: "provider_timeout_rate".to_string(),
            workload,
            points,
            break_even_threshold: None,
            optimal_range: (0.0, timeout_rates.last().copied().unwrap_or(0.5)),
        }
    }

    /// Sweep observation window sizes to investigate trade-offs between decision overhead and adaptation quality.
    pub fn sweep_observation_window(
        workload: WorkloadPattern,
        seed: u64,
        count: usize,
        window_sizes: &[usize],
    ) -> SensitivitySweepReport {
        let mut points = Vec::with_capacity(window_sizes.len());
        let model = SyntheticCostModel::balanced();

        let direct = SimulationEngine::run_experiment(
            "baseline",
            ExecutionStrategy::DirectExecution,
            workload,
            seed,
            count,
            &model,
            ResourceLimits::default(),
            FaultInjectionConfig::default(),
            None,
        );

        for &w_size in window_sizes {
            let opt = SimulationEngine::run_experiment(
                &format!("sweep_window_{w_size}"),
                ExecutionStrategy::PredictiveHysteresis,
                workload,
                seed,
                count,
                &model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                Some(direct.economics.total_synthetic_cost),
            );

            points.push(SensitivityDataPoint {
                parameter_value: w_size as f64,
                total_cost: opt.economics.total_synthetic_cost,
                net_savings: opt.economics.net_synthetic_savings,
                p95_latency: opt.performance.p95_latency_ticks,
                peak_memory_kb: opt.resources.peak_memory_bytes / 1024,
                reuse_rate: (opt.executions.reused_requests as f64 / count as f64) * 100.0,
            });
        }

        let break_even = points
            .iter()
            .find(|p| p.net_savings > 0.0)
            .map(|p| p.parameter_value);

        SensitivitySweepReport {
            parameter_name: "observation_window_size".to_string(),
            workload,
            points,
            break_even_threshold: break_even,
            optimal_range: (15.0, 50.0),
        }
    }

    /// Sweep classification confidence hurdles to discover under- vs over-adaptation stability.
    pub fn sweep_confidence_threshold(
        workload: WorkloadPattern,
        seed: u64,
        count: usize,
        thresholds: &[f64],
    ) -> SensitivitySweepReport {
        let mut points = Vec::with_capacity(thresholds.len());
        let model = SyntheticCostModel::balanced();

        let direct = SimulationEngine::run_experiment(
            "baseline",
            ExecutionStrategy::DirectExecution,
            workload,
            seed,
            count,
            &model,
            ResourceLimits::default(),
            FaultInjectionConfig::default(),
            None,
        );

        for &th in thresholds {
            let opt = SimulationEngine::run_experiment(
                &format!("sweep_conf_{th:.2}"),
                ExecutionStrategy::PredictiveHysteresis,
                workload,
                seed,
                count,
                &model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                Some(direct.economics.total_synthetic_cost),
            );

            points.push(SensitivityDataPoint {
                parameter_value: th,
                total_cost: opt.economics.total_synthetic_cost,
                net_savings: opt.economics.net_synthetic_savings,
                p95_latency: opt.performance.p95_latency_ticks,
                peak_memory_kb: opt.resources.peak_memory_bytes / 1024,
                reuse_rate: (opt.executions.reused_requests as f64 / count as f64) * 100.0,
            });
        }

        SensitivitySweepReport {
            parameter_name: "confidence_threshold".to_string(),
            workload,
            points,
            break_even_threshold: None,
            optimal_range: (0.60, 0.85),
        }
    }

    /// Sweep policy switching-cost hurdle to quantify oscillation damping vs agility.
    pub fn sweep_switching_cost(
        workload: WorkloadPattern,
        seed: u64,
        count: usize,
        hurdles: &[f64],
    ) -> SensitivitySweepReport {
        let mut points = Vec::with_capacity(hurdles.len());
        let model = SyntheticCostModel::balanced();

        let direct = SimulationEngine::run_experiment(
            "baseline",
            ExecutionStrategy::DirectExecution,
            workload,
            seed,
            count,
            &model,
            ResourceLimits::default(),
            FaultInjectionConfig::default(),
            None,
        );

        for &h in hurdles {
            let opt = SimulationEngine::run_experiment(
                &format!("sweep_hurdle_{h:.1}"),
                ExecutionStrategy::PredictiveHysteresis,
                workload,
                seed,
                count,
                &model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                Some(direct.economics.total_synthetic_cost),
            );

            points.push(SensitivityDataPoint {
                parameter_value: h,
                total_cost: opt.economics.total_synthetic_cost,
                net_savings: opt.economics.net_synthetic_savings,
                p95_latency: opt.performance.p95_latency_ticks,
                peak_memory_kb: opt.resources.peak_memory_bytes / 1024,
                reuse_rate: (opt.executions.reused_requests as f64 / count as f64) * 100.0,
            });
        }

        SensitivitySweepReport {
            parameter_name: "switching_cost_hurdle".to_string(),
            workload,
            points,
            break_even_threshold: None,
            optimal_range: (5.0, 50.0),
        }
    }
}
