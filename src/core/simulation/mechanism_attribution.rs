// [LAYER: CORE]
//! Reproducible mechanism ablations, interaction estimates, and resource-pressure studies.

use std::collections::HashMap;

use crate::core::simulation::engine::SimulationEngine;
use crate::core::simulation::workload::WorkloadGenerator;
use crate::domain::mechanism_attribution::{
    InteractionKind, MechanismAttributionConfig, MechanismAttributionMatrix,
    MechanismAttributionReport, MechanismContribution, MechanismInteractionEffect,
    ProviderBreakEvenStudyReport, ProviderCostSweepPoint, ProviderCostSweepProfile,
};
use crate::domain::predictive::OptimizationMechanism;
use crate::domain::simulation::{CostProfileKind, ExecutionStrategy, WorkloadPattern};

const ABLATION_STRATEGIES: [ExecutionStrategy; 15] = [
    ExecutionStrategy::DirectExecution,
    ExecutionStrategy::JoyRideOnly,
    ExecutionStrategy::SingleFlightOnly,
    ExecutionStrategy::BroccoliDbOnly,
    ExecutionStrategy::CasOnly,
    ExecutionStrategy::JoyRideSingleFlightOnly,
    ExecutionStrategy::JoyRideBroccoliDb,
    ExecutionStrategy::JoyRideCas,
    ExecutionStrategy::SingleFlightBroccoliDb,
    ExecutionStrategy::SingleFlightCas,
    ExecutionStrategy::BroccoliDbCas,
    ExecutionStrategy::JoyRideSingleFlightBroccoliDb,
    ExecutionStrategy::FullGalx,
    ExecutionStrategy::AdaptiveGalx,
    ExecutionStrategy::OracleUpperBound,
];

impl SimulationEngine {
    pub fn run_mechanism_attribution(
        config: MechanismAttributionConfig,
    ) -> MechanismAttributionReport {
        let tenant_count = if config.workload == WorkloadPattern::MultiTenant {
            5
        } else {
            1
        };
        let mut requests = WorkloadGenerator::generate(
            config.workload,
            config.request_count,
            config.seed,
            tenant_count,
        );
        requests.sort_by_key(|request| request.arrival_tick);

        let mut reports = Vec::with_capacity(ABLATION_STRATEGIES.len());
        for (index, strategy) in ABLATION_STRATEGIES.iter().copied().enumerate() {
            let baseline_cost =
                reports
                    .first()
                    .map(|baseline: &crate::domain::simulation::SimulationReport| {
                        baseline.economics.total_synthetic_cost
                    });
            let (report, _) = SimulationEngine::run_experiment_with_requests(
                &format!("{} / {}", config.scenario_label, strategy.name()),
                strategy,
                config.workload,
                config.seed,
                requests.clone(),
                &config.cost_model,
                config.resource_limits.clone(),
                config.fault_config.clone(),
                baseline_cost,
                None,
            );
            debug_assert_eq!(report.request_count, requests.len());
            debug_assert_eq!(index, reports.len());
            reports.push(report);
        }

        let direct_cost = reports[0].economics.total_synthetic_cost;
        let by_strategy: HashMap<_, _> = reports
            .iter()
            .map(|report| (report.strategy, report.economics.total_synthetic_cost))
            .collect();
        let standalone = [
            (
                OptimizationMechanism::JoyRide,
                ExecutionStrategy::JoyRideOnly,
            ),
            (
                OptimizationMechanism::SingleFlight,
                ExecutionStrategy::SingleFlightOnly,
            ),
            (
                OptimizationMechanism::WriteBuffering,
                ExecutionStrategy::BroccoliDbOnly,
            ),
            (
                OptimizationMechanism::CasDeduplication,
                ExecutionStrategy::CasOnly,
            ),
        ];
        let contributions = standalone
            .iter()
            .map(|(mechanism, strategy)| {
                let total_cost = by_strategy[strategy];
                MechanismContribution {
                    mechanism: *mechanism,
                    standalone_strategy: *strategy,
                    total_cost,
                    net_savings_vs_direct: direct_cost - total_cost,
                    beneficial: total_cost < direct_cost,
                }
            })
            .collect();

        let savings = |strategy: ExecutionStrategy| direct_cost - by_strategy[&strategy];
        let interactions = vec![
            pair_effect(
                direct_cost,
                savings(ExecutionStrategy::JoyRideOnly),
                savings(ExecutionStrategy::SingleFlightOnly),
                ExecutionStrategy::JoyRideSingleFlightOnly,
                by_strategy[&ExecutionStrategy::JoyRideSingleFlightOnly],
                vec![
                    OptimizationMechanism::JoyRide,
                    OptimizationMechanism::SingleFlight,
                ],
            ),
            pair_effect(
                direct_cost,
                savings(ExecutionStrategy::JoyRideOnly),
                savings(ExecutionStrategy::BroccoliDbOnly),
                ExecutionStrategy::JoyRideBroccoliDb,
                by_strategy[&ExecutionStrategy::JoyRideBroccoliDb],
                vec![
                    OptimizationMechanism::JoyRide,
                    OptimizationMechanism::WriteBuffering,
                ],
            ),
            pair_effect(
                direct_cost,
                savings(ExecutionStrategy::JoyRideOnly),
                savings(ExecutionStrategy::CasOnly),
                ExecutionStrategy::JoyRideCas,
                by_strategy[&ExecutionStrategy::JoyRideCas],
                vec![
                    OptimizationMechanism::JoyRide,
                    OptimizationMechanism::CasDeduplication,
                ],
            ),
            pair_effect(
                direct_cost,
                savings(ExecutionStrategy::SingleFlightOnly),
                savings(ExecutionStrategy::BroccoliDbOnly),
                ExecutionStrategy::SingleFlightBroccoliDb,
                by_strategy[&ExecutionStrategy::SingleFlightBroccoliDb],
                vec![
                    OptimizationMechanism::SingleFlight,
                    OptimizationMechanism::WriteBuffering,
                ],
            ),
            pair_effect(
                direct_cost,
                savings(ExecutionStrategy::SingleFlightOnly),
                savings(ExecutionStrategy::CasOnly),
                ExecutionStrategy::SingleFlightCas,
                by_strategy[&ExecutionStrategy::SingleFlightCas],
                vec![
                    OptimizationMechanism::SingleFlight,
                    OptimizationMechanism::CasDeduplication,
                ],
            ),
            pair_effect(
                direct_cost,
                savings(ExecutionStrategy::BroccoliDbOnly),
                savings(ExecutionStrategy::CasOnly),
                ExecutionStrategy::BroccoliDbCas,
                by_strategy[&ExecutionStrategy::BroccoliDbCas],
                vec![
                    OptimizationMechanism::WriteBuffering,
                    OptimizationMechanism::CasDeduplication,
                ],
            ),
            triple_effect(
                direct_cost,
                [
                    savings(ExecutionStrategy::JoyRideOnly),
                    savings(ExecutionStrategy::SingleFlightOnly),
                    savings(ExecutionStrategy::BroccoliDbOnly),
                ],
                [
                    savings(ExecutionStrategy::JoyRideSingleFlightOnly),
                    savings(ExecutionStrategy::JoyRideBroccoliDb),
                    savings(ExecutionStrategy::SingleFlightBroccoliDb),
                ],
                savings(ExecutionStrategy::JoyRideSingleFlightBroccoliDb),
                ExecutionStrategy::JoyRideSingleFlightBroccoliDb,
                by_strategy[&ExecutionStrategy::JoyRideSingleFlightBroccoliDb],
            ),
            residual_effect(
                direct_cost,
                standalone
                    .map(|(_, strategy)| savings(strategy))
                    .iter()
                    .sum(),
                ExecutionStrategy::FullGalx,
                by_strategy[&ExecutionStrategy::FullGalx],
                vec![
                    OptimizationMechanism::JoyRide,
                    OptimizationMechanism::SingleFlight,
                    OptimizationMechanism::WriteBuffering,
                    OptimizationMechanism::CasDeduplication,
                ],
            ),
        ];

        MechanismAttributionReport {
            config,
            direct_cost,
            contributions,
            interactions,
            reports,
        }
    }

    pub fn run_mechanism_attribution_matrix(
        seed: u64,
        request_count: usize,
        cost_model: crate::domain::simulation::SyntheticCostModel,
    ) -> MechanismAttributionMatrix {
        let workloads = [
            WorkloadPattern::UniformRandom,
            WorkloadPattern::HighlyRepetitive,
            WorkloadPattern::Zipfian,
            WorkloadPattern::Bursty,
            WorkloadPattern::ConcurrentHotKeys,
            WorkloadPattern::MultiTenant,
            WorkloadPattern::LargePayload,
            WorkloadPattern::HighChurn,
            WorkloadPattern::Mixed,
            WorkloadPattern::Adversarial,
        ];
        MechanismAttributionMatrix {
            cost_profile: cost_model.profile_kind,
            seed,
            request_count,
            experiments: workloads
                .into_iter()
                .map(|workload| {
                    Self::run_mechanism_attribution(MechanismAttributionConfig {
                        scenario_label: workload.name().to_string(),
                        workload,
                        seed,
                        request_count,
                        cost_model: cost_model.clone(),
                        ..Default::default()
                    })
                })
                .collect(),
        }
    }

    pub fn run_resource_pressure_matrix(
        base: MechanismAttributionConfig,
    ) -> MechanismAttributionMatrix {
        let cost_profile = base.cost_model.profile_kind;
        let seed = base.seed;
        let request_count = base.request_count;
        let experiments = pressure_configs(base)
            .into_iter()
            .map(Self::run_mechanism_attribution)
            .collect();
        MechanismAttributionMatrix {
            cost_profile,
            seed,
            request_count,
            experiments,
        }
    }

    pub fn run_provider_break_even_reconciliation(
        workload: WorkloadPattern,
        seed: u64,
        common_request_count: usize,
    ) -> ProviderBreakEvenStudyReport {
        let multipliers = vec![
            0.0, 0.01, 0.025, 0.05, 0.075, 0.08, 0.1, 0.15, 0.25, 0.5, 1.0,
        ];
        let base_cost_model = crate::domain::simulation::SyntheticCostModel::balanced();
        let profiles = vec![
            provider_sweep_profile(
                "Commission 7 documented matrix reconstruction (full fixed stack)",
                workload,
                seed,
                common_request_count,
                &[
                    ExecutionStrategy::DirectExecution,
                    ExecutionStrategy::FullGalx,
                ],
                &base_cost_model,
                &multipliers,
            ),
            provider_sweep_profile(
                "Commission 7 sensitivity harness reconstruction (40 requests)",
                workload,
                seed,
                40,
                &[
                    ExecutionStrategy::DirectExecution,
                    ExecutionStrategy::FullGalx,
                ],
                &base_cost_model,
                &multipliers,
            ),
            provider_sweep_profile(
                "Commission 8 reconstruction (predictive policies)",
                workload,
                seed,
                common_request_count,
                &[
                    ExecutionStrategy::DirectExecution,
                    ExecutionStrategy::FullGalx,
                    ExecutionStrategy::AdaptiveGalx,
                    ExecutionStrategy::PredictiveEconomic,
                    ExecutionStrategy::PredictiveHysteresis,
                    ExecutionStrategy::OracleUpperBound,
                ],
                &base_cost_model,
                &multipliers,
            ),
            provider_sweep_profile(
                "Commission 9 matched mechanism set",
                workload,
                seed,
                common_request_count,
                &ABLATION_STRATEGIES,
                &base_cost_model,
                &multipliers,
            ),
        ];
        ProviderBreakEvenStudyReport {
            workload,
            seed,
            base_cost_model,
            provider_cost_multipliers: multipliers,
            profiles,
        }
    }
}

fn provider_sweep_profile(
    label: &str,
    workload: WorkloadPattern,
    seed: u64,
    request_count: usize,
    strategies: &[ExecutionStrategy],
    base_cost_model: &crate::domain::simulation::SyntheticCostModel,
    multipliers: &[f64],
) -> ProviderCostSweepProfile {
    let mut points = Vec::with_capacity(multipliers.len());
    for multiplier in multipliers {
        let mut cost_model = base_cost_model.clone();
        cost_model.provider_invocation_cost =
            (cost_model.provider_invocation_cost as f64 * multiplier) as u64;
        cost_model.profile_kind = CostProfileKind::Custom;
        let direct = SimulationEngine::run_experiment(
            label,
            ExecutionStrategy::DirectExecution,
            workload,
            seed,
            request_count,
            &cost_model,
            crate::domain::simulation::ResourceLimits::default(),
            crate::domain::simulation::FaultInjectionConfig::default(),
            None,
        );
        let direct_cost = direct.economics.total_synthetic_cost;
        let mut reports = vec![direct];
        for strategy in strategies
            .iter()
            .copied()
            .filter(|strategy| *strategy != ExecutionStrategy::DirectExecution)
        {
            reports.push(SimulationEngine::run_experiment(
                label,
                strategy,
                workload,
                seed,
                request_count,
                &cost_model,
                crate::domain::simulation::ResourceLimits::default(),
                crate::domain::simulation::FaultInjectionConfig::default(),
                Some(direct_cost),
            ));
        }
        points.push(ProviderCostSweepPoint {
            multiplier: *multiplier,
            direct_cost,
            reports,
        });
    }

    let break_even_by_strategy = strategies
        .iter()
        .copied()
        .filter(|strategy| *strategy != ExecutionStrategy::DirectExecution)
        .map(|strategy| {
            let crossing = points.iter().find_map(|point| {
                point
                    .reports
                    .iter()
                    .find(|report| report.strategy == strategy)
                    .filter(|report| report.economics.net_synthetic_savings > 0.0)
                    .map(|_| point.multiplier)
            });
            (strategy, crossing)
        })
        .collect();

    ProviderCostSweepProfile {
        label: label.to_string(),
        request_count,
        points,
        break_even_by_strategy,
    }
}

fn pressure_configs(base: MechanismAttributionConfig) -> Vec<MechanismAttributionConfig> {
    let mut configurations = Vec::new();
    configurations.push(base.clone());

    let mut memory_limited = base.clone();
    memory_limited.scenario_label = "resource pressure: 16 KiB memory".into();
    memory_limited.resource_limits.max_memory_bytes = 16 * 1024;
    configurations.push(memory_limited);

    let mut memory_ample = base.clone();
    memory_ample.scenario_label = "resource pressure: 512 MiB memory".into();
    memory_ample.resource_limits.max_memory_bytes = 512 * 1024 * 1024;
    configurations.push(memory_ample);

    for (label, concurrency) in [("limited concurrency", 2), ("high concurrency", 64)] {
        let mut config = base.clone();
        config.scenario_label = format!("resource pressure: {label}");
        config.resource_limits.max_concurrent_executions = concurrency;
        configurations.push(config);
    }

    let mut provider_free = base.clone();
    provider_free.scenario_label = "cost sensitivity: provider cost 0.0x".into();
    provider_free.cost_model.provider_invocation_cost = 0;
    provider_free.cost_model.profile_kind = CostProfileKind::Custom;
    configurations.push(provider_free);

    let mut provider_low = base.clone();
    provider_low.scenario_label = "cost sensitivity: provider cost 0.08x".into();
    provider_low.cost_model.provider_invocation_cost = provider_low
        .cost_model
        .provider_invocation_cost
        .saturating_mul(8)
        / 100;
    provider_low.cost_model.profile_kind = CostProfileKind::Custom;
    configurations.push(provider_low);

    let mut storage_expensive = base.clone();
    storage_expensive.scenario_label = "cost sensitivity: database/storage 10x".into();
    storage_expensive.cost_model.database_read_cost = storage_expensive
        .cost_model
        .database_read_cost
        .saturating_mul(10);
    storage_expensive.cost_model.database_write_cost = storage_expensive
        .cost_model
        .database_write_cost
        .saturating_mul(10);
    storage_expensive.cost_model.storage_read_cost = storage_expensive
        .cost_model
        .storage_read_cost
        .saturating_mul(10);
    storage_expensive.cost_model.storage_write_cost = storage_expensive
        .cost_model
        .storage_write_cost
        .saturating_mul(10);
    storage_expensive.cost_model.database_commit_cost = storage_expensive
        .cost_model
        .database_commit_cost
        .saturating_mul(10);
    storage_expensive.cost_model.profile_kind = CostProfileKind::Custom;
    configurations.push(storage_expensive);

    let mut failures = base.clone();
    failures.scenario_label = "failure pressure: 10% provider/storage failures".into();
    failures.fault_config.enabled = true;
    failures.fault_config.provider_timeout_rate = 0.10;
    failures.fault_config.storage_write_failure_rate = 0.10;
    failures.fault_config.leader_panic_rate = 0.10;
    configurations.push(failures);

    let mut recoverable_failures = base.clone();
    recoverable_failures.scenario_label =
        "failure recovery: 10% provider/storage failures (idempotency enabled)".into();
    recoverable_failures.workload = WorkloadPattern::UniformRandom;
    recoverable_failures.fault_config.enabled = true;
    recoverable_failures.fault_config.provider_timeout_rate = 0.10;
    recoverable_failures.fault_config.storage_write_failure_rate = 0.10;
    configurations.push(recoverable_failures);

    if base.workload != WorkloadPattern::LargePayload {
        let mut large_payload = base;
        large_payload.scenario_label = "payload pressure: large payload workload".into();
        large_payload.workload = WorkloadPattern::LargePayload;
        configurations.push(large_payload);
    }
    configurations
}

fn pair_effect(
    direct_cost: f64,
    left_savings: f64,
    right_savings: f64,
    combined_strategy: ExecutionStrategy,
    combined_cost: f64,
    mechanisms: Vec<OptimizationMechanism>,
) -> MechanismInteractionEffect {
    let interaction = direct_cost - combined_cost - left_savings - right_savings;
    interaction_record(
        direct_cost,
        combined_cost,
        interaction,
        combined_strategy,
        mechanisms,
    )
}

#[allow(clippy::too_many_arguments)]
fn triple_effect(
    direct_cost: f64,
    singles: [f64; 3],
    pairs: [f64; 3],
    combined_savings: f64,
    combined_strategy: ExecutionStrategy,
    combined_cost: f64,
) -> MechanismInteractionEffect {
    let interaction = combined_savings - pairs.iter().sum::<f64>() + singles.iter().sum::<f64>();
    interaction_record(
        direct_cost,
        combined_cost,
        interaction,
        combined_strategy,
        vec![
            OptimizationMechanism::JoyRide,
            OptimizationMechanism::SingleFlight,
            OptimizationMechanism::WriteBuffering,
        ],
    )
}

fn residual_effect(
    direct_cost: f64,
    standalone_savings: f64,
    combined_strategy: ExecutionStrategy,
    combined_cost: f64,
    mechanisms: Vec<OptimizationMechanism>,
) -> MechanismInteractionEffect {
    let interaction = direct_cost - combined_cost - standalone_savings;
    interaction_record(
        direct_cost,
        combined_cost,
        interaction,
        combined_strategy,
        mechanisms,
    )
}

fn interaction_record(
    direct_cost: f64,
    combined_cost: f64,
    interaction_effect: f64,
    combined_strategy: ExecutionStrategy,
    mechanisms: Vec<OptimizationMechanism>,
) -> MechanismInteractionEffect {
    let kind = if combined_cost > direct_cost {
        InteractionKind::Counterproductive
    } else if interaction_effect.abs() < 0.5 {
        InteractionKind::Additive
    } else if interaction_effect > 0.0 {
        InteractionKind::Synergistic
    } else {
        InteractionKind::Antagonistic
    };
    MechanismInteractionEffect {
        mechanisms,
        combined_strategy,
        interaction_effect,
        combined_cost,
        direct_cost,
        kind,
    }
}
