// [LAYER: CORE]
//! Offline capacity study built on Commission 12 causal execution traces.

use crate::core::simulation::capacity_study::executor::evaluate_prepared;
use crate::core::simulation::capacity_study::provider_scheduler::{
    schedule_pool, ProviderAttemptEvent, ProviderTask,
};
use crate::core::simulation::workload::WorkloadGenerator;
use crate::domain::simulation::{
    ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationReport, SyntheticCostModel,
    SyntheticRequest, WorkloadPattern,
};

use super::scaling::build_scaling_results;
use super::types::*;
use crate::core::simulation::engine::SimulationEngine;

pub(super) const SLO_P95_MS: u64 = 3_000;
pub(super) const SLO_ERROR_PERCENT: f64 = 1.0;
const SLO_UTILIZATION_PERCENT: f64 = 85.0;

#[derive(Clone, Copy)]
pub(super) struct Candidate {
    pub(super) name: &'static str,
    pub(super) strategy: ExecutionStrategy,
}

pub(super) const CANDIDATES: [Candidate; 6] = [
    Candidate {
        name: "A_direct_execution",
        strategy: ExecutionStrategy::DirectExecution,
    },
    Candidate {
        name: "B_joyride_only",
        strategy: ExecutionStrategy::JoyRideOnly,
    },
    Candidate {
        name: "C_single_flight_only",
        strategy: ExecutionStrategy::SingleFlightOnly,
    },
    Candidate {
        name: "D_joyride_plus_single_flight",
        strategy: ExecutionStrategy::JoyRideSingleFlightOnly,
    },
    Candidate {
        name: "E_full_galx_reference",
        strategy: ExecutionStrategy::FullGalx,
    },
    Candidate {
        name: "F_selective_galx_with_bypass",
        strategy: ExecutionStrategy::JoyRideSingleFlightOnly,
    },
];

pub fn default_capacity_study_config() -> CapacityStudyConfig {
    let pool =
        |name: &str, concurrency, rps, burst, service, tokens_per_second| ProviderPoolProfile {
            name: name.into(),
            max_concurrency: concurrency,
            requests_per_second: rps,
            burst_tokens: burst,
            base_service_ms: service,
            latency_jitter_ms: 250,
            tokens_per_second,
            provider_timeout_ms: 5_000,
            throttle_probability: 0.025,
            failure_probability: 0.015,
            outage_start_ms: None,
            outage_end_ms: None,
            max_retries: 2,
            retry_backoff_ms: 120,
        };
    let profiles = [
        ("provider_limited", 4.0, 512.0, 8.0, 8.0, 12.0, 4.0),
        ("cpu_limited", 0.02, 256.0, 32.0, 80.0, 100.0, 16.0),
        ("database_limited", 16.0, 512.0, 2.0, 0.2, 100.0, 16.0),
        ("network_limited", 16.0, 512.0, 32.0, 80.0, 0.02, 16.0),
        ("memory_limited", 16.0, 0.5, 32.0, 80.0, 100.0, 16.0),
        ("storage_limited", 16.0, 512.0, 32.0, 80.0, 100.0, 0.08),
        ("balanced", 8.0, 512.0, 12.0, 40.0, 20.0, 8.0),
    ]
    .into_iter()
    .map(
        |(name, cpu, mem, db, db_rate, net, storage)| CapacityProfile {
            name: name.into(),
            provider_pools: if name == "provider_limited" {
                vec![
                    pool("primary", 2, 2.5, 4, 850, 900),
                    pool("secondary", 3, 4.0, 6, 1_150, 1_500),
                ]
            } else {
                vec![
                    pool("primary", 32, 80.0, 80, 500, 2_000),
                    pool("secondary", 32, 80.0, 80, 650, 2_000),
                ]
            },
            app_cpu_cores: cpu,
            app_memory_mib: mem,
            database_connections: db as usize,
            database_ops_per_second: db_rate,
            network_mbps: net,
            storage_ops_per_second: storage,
            request_deadline_ms: 6_000,
            cache_ttl_ms: 30_000,
            cache_lookup_cpu_ms: 0.18,
            cache_entry_kib: 12.0,
            baseline_cpu_ms_per_request: 4.0,
            database_ms_per_operation: 1.5,
            ingress_bytes_per_request: 1_024,
            egress_bytes_per_request: 2_048,
            provider_payload_bytes: 8_192,
            storage_ops_per_request: 0.08,
        },
    )
    .collect();
    CapacityStudyConfig {
        profiles,
        increasing_demand_rps: vec![1.0, 2.0, 4.0, 8.0, 12.0],
        constant_competing_rps: 0.5,
        capacity_value_per_additional_request_usd: 0.002,
        monthly_provider_capacity_unit_cost_usd: 120.0,
        minimum_capacity_units: 1,
        scale_out_threshold_percent: 70.0,
        scale_cooldown_ms: 60_000,
        downscale_delay_ms: 300_000,
    }
}

pub fn run_commission13_study(seed: u64, request_count: usize) -> Commission13StudyReport {
    run_commission13_study_with_config(seed, request_count, default_capacity_study_config())
        .expect("built-in Commission 13 profile is valid")
}

pub fn run_commission13_study_with_config(
    seed: u64,
    request_count: usize,
    config: CapacityStudyConfig,
) -> Result<Commission13StudyReport, String> {
    validate_config(&config)?;
    let count = request_count.clamp(8, 1_000);
    let mut constant_demand = Vec::new();
    let mut provider_execution_trace = Vec::new();
    let comparisons = [
        (
            "repetitive_vs_cold_unique",
            WorkloadPattern::HighlyRepetitive,
            WorkloadPattern::UniformRandom,
        ),
        (
            "zipfian_vs_high_churn",
            WorkloadPattern::Zipfian,
            WorkloadPattern::HighChurn,
        ),
        (
            "bursty_vs_mixed",
            WorkloadPattern::Bursty,
            WorkloadPattern::Mixed,
        ),
        (
            "concurrent_duplicates_vs_cold_unique",
            WorkloadPattern::ConcurrentHotKeys,
            WorkloadPattern::UniformRandom,
        ),
        (
            "large_payload_vs_mixed",
            WorkloadPattern::LargePayload,
            WorkloadPattern::Mixed,
        ),
        (
            "multi_tenant_write_vs_high_churn",
            WorkloadPattern::MultiTenant,
            WorkloadPattern::HighChurn,
        ),
    ];
    for (profile_index, profile) in config.profiles.iter().enumerate() {
        for (case_index, (name, target, background)) in comparisons.iter().enumerate() {
            let mut runs = Vec::new();
            for candidate in &CANDIDATES {
                let target_strategy = strategy_for(*candidate, *target);
                let background_strategy = if candidate.name == "F_selective_galx_with_bypass" {
                    ExecutionStrategy::DirectExecution
                } else {
                    candidate.strategy
                };
                let run = evaluate_case(
                    seed + (profile_index * 100 + case_index * 10) as u64,
                    count,
                    profile,
                    &config,
                    name,
                    *target,
                    *background,
                    config.constant_competing_rps,
                    target_strategy,
                    background_strategy,
                    candidate.name,
                    config.constant_competing_rps.max(0.1),
                );
                provider_execution_trace.extend(run.1.iter().cloned());
                runs.push(run.0);
            }
            constant_demand.push(ConstantDemandComparison {
                name: name.to_string(),
                target_workload: target.name().into(),
                competing_workload: background.name().into(),
                capacity_profile: profile.name.clone(),
                runs,
            });
        }
    }

    let saturation_profiles: Vec<_> = config.profiles.iter().collect();
    let saturation_workloads = [
        WorkloadPattern::HighlyRepetitive,
        WorkloadPattern::UniformRandom,
        WorkloadPattern::Zipfian,
        WorkloadPattern::ConcurrentHotKeys,
        WorkloadPattern::LargePayload,
    ];
    let mut saturation_curves = Vec::new();
    for (pi, profile) in saturation_profiles.iter().enumerate() {
        for (wi, workload) in saturation_workloads.iter().enumerate() {
            for candidate in &CANDIDATES {
                for rate in &config.increasing_demand_rps {
                    let (run, trace) = evaluate_case(
                        seed + 10_000 + (pi * 1_000 + wi * 100) as u64,
                        count.min(40),
                        profile,
                        &config,
                        "increasing_demand",
                        *workload,
                        WorkloadPattern::UniformRandom,
                        0.0,
                        strategy_for(*candidate, *workload),
                        ExecutionStrategy::DirectExecution,
                        candidate.name,
                        *rate,
                    );
                    provider_execution_trace.extend(trace);
                    let errors = ratio(run.failed_or_deadline_requests, run.target_requests.max(1));
                    let max_util = run
                        .resources
                        .iter()
                        .map(|r| r.utilization_percent)
                        .fold(0.0, f64::max);
                    saturation_curves.push(SaturationPoint {
                        workload: workload.name().into(),
                        capacity_profile: profile.name.clone(),
                        configuration: candidate.name.into(),
                        offered_target_rps: *rate,
                        offered_competing_rps: 0.0,
                        target_useful_completed: run.target_useful_completed,
                        competing_useful_completed: 0,
                        total_useful_completed: run.total_useful_completed,
                        useful_throughput_per_second: run.useful_throughput_per_second,
                        request_latency_p95_ms: run.maximum_request_latency_p95_ms,
                        error_rate_percent: errors,
                        maximum_resource_utilization_percent: max_util,
                        estimated_max_sustainable_useful_rps: run
                            .estimated_max_sustainable_useful_rps,
                        limiting_resource: run.limiting_resource.clone(),
                        queue_depth_at_end: run.peak_queue_depth,
                        saturation_boundary_crossed: errors > SLO_ERROR_PERCENT
                            || max_util > SLO_UTILIZATION_PERCENT,
                        passes_predeclared_slo: errors <= SLO_ERROR_PERCENT
                            && run.maximum_request_latency_p95_ms <= SLO_P95_MS
                            && max_util <= SLO_UTILIZATION_PERCENT,
                    });
                }
            }
        }
    }

    let mut sensitivity = Vec::new();
    if let Some(profile) = config
        .profiles
        .iter()
        .find(|p| p.name == "provider_limited")
        .or(config.profiles.first())
    {
        for reuse in [0.0, 0.25, 0.50, 0.75, 0.90] {
            for rate in [2.0, 6.0, 10.0] {
                let mut requests = make_requests(
                    WorkloadPattern::UniformRandom,
                    count.min(80),
                    seed + 20_000 + (reuse * 100.0) as u64,
                    rate,
                    "sensitivity",
                    "tenant_sensitivity",
                );
                apply_reuse_fraction(&mut requests, reuse);
                for candidate in [CANDIDATES[0], CANDIDATES[3]] {
                    let run = evaluate_prepared(
                        seed + 21_000,
                        profile,
                        &config,
                        "reuse_concurrency_sensitivity",
                        "sensitivity",
                        requests.clone(),
                        None,
                        candidate.strategy,
                        ExecutionStrategy::DirectExecution,
                        candidate.name,
                        rate,
                        0.0,
                        false,
                    );
                    provider_execution_trace.extend(run.1.iter().cloned());
                    sensitivity.push(run.0);
                }
            }
        }
    }

    let scaling_results = build_scaling_results(&saturation_curves, &config);
    let hypothetical_capacity_envelope = HypotheticalCapacityEnvelope {
        total_spend_usd: 100_000.0,
        database_spend_usd: 50_000.0,
        other_spend_usd: 50_000.0,
        max_database_coverage_usd: 22_500.0,
        unresolved_waste_low_usd: 4_000.0,
        unresolved_waste_high_usd: 7_500.0,
        realized_savings_usd: 0.0,
        capacity_value_is_separate: true,
    };
    Ok(Commission13StudyReport {
        commission: "Commission 13 — Capacity Liberation, Useful Throughput & Infrastructure Efficiency".into(),
        seed, request_count: count, observation_window_ms: 60_000,
        predeclared_latency_slo_p95_ms: SLO_P95_MS,
        predeclared_error_rate_slo_percent: SLO_ERROR_PERCENT,
        predeclared_utilization_ceiling_percent: SLO_UTILIZATION_PERCENT,
        study_configuration: config, constant_demand, saturation_curves, scaling_results,
        capacity_multiplication_sensitivity: sensitivity,
        provider_execution_trace, economic_envelope: hypothetical_capacity_envelope,
        findings: vec![
            "Capacity release is resource-specific; provider-slot headroom does not imply CPU, database, memory, storage, or network headroom.".into(),
            "Only successfully completed logical requests count as useful throughput; retries and duplicate provider attempts remain resource consumption.".into(),
            "Capacity value and modeled deferred expansion are reported separately from realized cash savings.".into(),
            "The full GALX reference and selective-bypass candidate are compared with direct, JoyRide, Single-flight, and the minimum pair.".into(),
        ],
        gaps: vec![
            "All capacity, service-time, workload and scaling results are deterministic synthetic model output; no provider or production system was contacted.".into(),
            "Representative replay, staging instrumentation, memory pressure behavior, deployment reconciliation and observed invoices remain required before production claims.".into(),
            "The scheduler approximates CPU, database and network phases; it is a capacity sensitivity model, not a calibrated deployment digital twin.".into(),
        ], synthetic_only: true,
    })
}

fn validate_config(config: &CapacityStudyConfig) -> Result<(), String> {
    if config.profiles.is_empty() || config.increasing_demand_rps.is_empty() {
        return Err("Commission 13 needs at least one capacity profile and one demand rate".into());
    }
    if config
        .increasing_demand_rps
        .iter()
        .any(|rate| !rate.is_finite() || *rate <= 0.0)
    {
        return Err("demand rates must be finite and positive".into());
    }
    if !config.capacity_value_per_additional_request_usd.is_finite()
        || config.capacity_value_per_additional_request_usd < 0.0
        || !config.scale_out_threshold_percent.is_finite()
        || !(0.0..=100.0).contains(&config.scale_out_threshold_percent)
        || !config.constant_competing_rps.is_finite()
        || config.constant_competing_rps < 0.0
        || !config.monthly_provider_capacity_unit_cost_usd.is_finite()
        || config.monthly_provider_capacity_unit_cost_usd < 0.0
    {
        return Err(
            "capacity value must be nonnegative and scale threshold must be in [0, 100]".into(),
        );
    }
    for profile in &config.profiles {
        let mut pool_names = std::collections::HashSet::new();
        if profile.provider_pools.is_empty()
            || profile.provider_pools.iter().any(|pool| {
                !pool_names.insert(&pool.name)
                    || pool.max_concurrency == 0
                    || pool.requests_per_second <= 0.0
                    || pool.tokens_per_second == 0
                    || pool.provider_timeout_ms == 0
                    || pool.throttle_probability > 1.0
                    || pool.failure_probability > 1.0
                    || pool.throttle_probability < 0.0
                    || pool.failure_probability < 0.0
            })
        {
            return Err(format!(
                "profile '{}' has an invalid provider pool",
                profile.name
            ));
        }
        if [
            profile.app_cpu_cores,
            profile.app_memory_mib,
            profile.database_ops_per_second,
            profile.network_mbps,
            profile.storage_ops_per_second,
        ]
        .iter()
        .any(|value| !value.is_finite() || *value <= 0.0)
        {
            return Err(format!(
                "profile '{}' resource capacities must be finite and positive",
                profile.name
            ));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn evaluate_case(
    seed: u64,
    count: usize,
    profile: &CapacityProfile,
    config: &CapacityStudyConfig,
    workload: &str,
    target_pattern: WorkloadPattern,
    background_pattern: WorkloadPattern,
    competing_rps: f64,
    target_strategy: ExecutionStrategy,
    background_strategy: ExecutionStrategy,
    candidate_name: &str,
    target_rate: f64,
) -> (CapacityRun, Vec<ProviderAttemptEvent>) {
    let target = make_requests(
        target_pattern,
        count,
        seed,
        target_rate,
        "target",
        "tenant_target",
    );
    let background = if competing_rps > 0.0 {
        let mut requests = make_requests(
            background_pattern,
            count,
            seed + 1,
            competing_rps,
            "background",
            "tenant_background",
        );
        let phase_shift_ticks = (50.0 / competing_rps.max(0.1)).round() as u64;
        for request in &mut requests {
            request.arrival_tick = request.arrival_tick.saturating_add(phase_shift_ticks);
        }
        Some(requests)
    } else {
        None
    };
    evaluate_prepared(
        seed,
        profile,
        config,
        workload,
        target_pattern.name(),
        target,
        background,
        target_strategy,
        background_strategy,
        candidate_name,
        target_rate,
        competing_rps,
        false,
    )
}

pub(super) struct PreparedWorkload {
    pub(super) requests: Vec<SyntheticRequest>,
    pub(super) report: SimulationReport,
    pub(super) is_background: bool,
}

fn make_requests(
    pattern: WorkloadPattern,
    count: usize,
    seed: u64,
    rate: f64,
    prefix: &str,
    tenant: &str,
) -> Vec<SyntheticRequest> {
    let tenants = if pattern == WorkloadPattern::MultiTenant {
        4
    } else {
        1
    };
    let mut requests = WorkloadGenerator::generate(pattern, count, seed, tenants);
    for (index, request) in requests.iter_mut().enumerate() {
        request.request_id = format!("{prefix}_{index:06}");
        request.tenant_id = if tenants > 1 {
            format!("{tenant}_{}", index % tenants)
        } else {
            tenant.into()
        };
        if pattern == WorkloadPattern::MultiTenant {
            request.is_side_effecting = index % 5 != 0;
        }
        request.arrival_tick = if pattern == WorkloadPattern::ConcurrentHotKeys {
            (index / 10) as u64 * (1_000.0 / rate.max(0.1)) as u64
        } else if pattern == WorkloadPattern::Bursty && index % 10 < 5 {
            ((index / 10) * 5) as u64 * (100.0 / rate.max(0.1)) as u64
        } else {
            (index as f64 * 100.0 / rate.max(0.1)).round() as u64
        };
    }
    requests
}

pub(super) fn prepare_existing(
    requests: Vec<SyntheticRequest>,
    name: &str,
    seed: u64,
    strategy: ExecutionStrategy,
) -> PreparedWorkload {
    let report = SimulationEngine::run_experiment_with_requests(
        &format!("commission13_{name}"),
        strategy,
        WorkloadPattern::Mixed,
        seed,
        requests.clone(),
        &SyntheticCostModel::default(),
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        None,
        None,
    )
    .0;
    let is_background = requests
        .first()
        .is_some_and(|request| request.request_id.starts_with("background"));
    PreparedWorkload {
        requests,
        report,
        is_background,
    }
}

fn strategy_for(candidate: Candidate, workload: WorkloadPattern) -> ExecutionStrategy {
    if candidate.name == "F_selective_galx_with_bypass"
        && matches!(
            workload,
            WorkloadPattern::UniformRandom
                | WorkloadPattern::HighChurn
                | WorkloadPattern::LargePayload
                | WorkloadPattern::Adversarial
        )
    {
        ExecutionStrategy::DirectExecution
    } else {
        candidate.strategy
    }
}

fn apply_reuse_fraction(requests: &mut [SyntheticRequest], fraction: f64) {
    let reused = (requests.len() as f64 * fraction.clamp(0.0, 1.0)).round() as usize;
    for (index, request) in requests.iter_mut().enumerate() {
        request.execution_identity = if index < reused {
            format!("reuse_{}", index % 4)
        } else {
            format!("unique_{index}")
        };
    }
}

pub(super) fn arrival_ms(request: &SyntheticRequest) -> u64 {
    request.arrival_tick.saturating_mul(10)
}

pub(super) struct DirectProviderBaseline {
    pub(super) background_completed: u64,
    pub(super) provider_service_ms: u64,
}

pub(super) fn direct_provider_baseline(
    target: &[SyntheticRequest],
    background: &[SyntheticRequest],
    profile: &CapacityProfile,
    seed: u64,
) -> DirectProviderBaseline {
    let requests = target.iter().chain(background).collect::<Vec<_>>();
    let mut background_completed = 0u64;
    let mut provider_service_ms = 0u64;
    for pool in &profile.provider_pools {
        let tasks = requests
            .iter()
            .filter(|request| {
                let desired =
                    if request.payload_bytes > 64 * 1024 && profile.provider_pools.len() > 1 {
                        &profile.provider_pools[1].name
                    } else {
                        &profile.provider_pools[0].name
                    };
                desired == &pool.name
            })
            .map(|request| ProviderTask {
                request_id: request.request_id.clone(),
                tenant_id: request.tenant_id.clone(),
                provider_pool: pool.name.clone(),
                arrival_ms: arrival_ms(request),
                deadline_ms: arrival_ms(request).saturating_add(profile.request_deadline_ms),
                priority: 1,
                input_tokens: 900 + (request.payload_bytes / 256) as u64,
                output_tokens: 300 + request.expected_tokens as u64,
                is_background: true,
            })
            .collect();
        let result = schedule_pool(tasks, pool, seed);
        provider_service_ms = provider_service_ms.saturating_add(
            result
                .events
                .iter()
                .filter(|event| event.started_ms.is_some())
                .map(|event| event.service_ms)
                .sum::<u64>(),
        );
        background_completed += background
            .iter()
            .filter(|request| {
                result
                    .outcomes
                    .get(&request.request_id)
                    .is_some_and(|outcome| outcome.success)
            })
            .count() as u64;
    }
    DirectProviderBaseline {
        background_completed,
        provider_service_ms,
    }
}

pub(super) fn percentile(values: &[u64], percentile: f64) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let index = ((values.len() as f64 * percentile).ceil() as usize)
        .saturating_sub(1)
        .min(values.len() - 1);
    values[index]
}

pub(super) fn ratio(numerator: u64, denominator: u64) -> f64 {
    numerator as f64 * 100.0 / denominator.max(1) as f64
}

pub(super) fn tenant_pseudonym(tenant: &str) -> String {
    let hash = tenant.bytes().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    format!("tenant_{hash:016x}")
}
