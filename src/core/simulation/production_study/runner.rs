// [LAYER: CORE]
//! Commission 11 provider-neutral cost reconstruction and workload surfaces.

use std::collections::BTreeSet;

use super::types::*;
use crate::core::simulation::engine::SimulationEngine;
use crate::core::simulation::workload::WorkloadGenerator;
use crate::domain::causal_trace::{CausalOperation, CausalTraceRecord, OperationTreatment};
use crate::domain::predictive::{TransitionKind, TransitionScenario};
use crate::domain::production_infrastructure::{
    BillingModel, SyntheticInfrastructureProfile, SyntheticWorkloadPopulation,
};
use crate::domain::simulation::{
    ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationReport, SyntheticCostModel,
    SyntheticRequest, WorkloadPattern,
};

const DB_ADDRESSABLE_CAP: f64 = 0.45;
const DB_UNRESOLVED_LOW: f64 = 0.08;
const DB_UNRESOLVED_HIGH: f64 = 0.15;

pub fn bill_report(
    report: &SimulationReport,
    profile: &SyntheticInfrastructureProfile,
) -> InfrastructureBill {
    let ops = &report.operations;
    let resources = &report.resources;
    let sample_share = report.request_count as f64 / profile.reference_monthly_requests as f64;
    let variable_share = match profile.billing_model {
        BillingModel::RequestBased => 1.0,
        BillingModel::Provisioned => 0.0,
        BillingModel::Hybrid => profile.hybrid_variable_share,
    };
    let fixed_share = 1.0 - variable_share;
    let db_requests = (ops.database_reads as f64 * profile.database_read_per_million
        + ops.database_writes as f64
            * profile.database_write_per_million
            * profile.database_write_amplification
        + ops.database_commit_operations as f64 * profile.database_commit_per_million)
        / 1_000_000.0;
    let active_seconds = (report.performance.total_simulated_ticks as f64 / 100.0).max(0.01);
    let db_ops_per_second = ops.total_database_operations() as f64 / active_seconds;
    let demanded_units = (db_ops_per_second / profile.database_ops_per_second_per_unit)
        .ceil()
        .max(1.0) as u64;
    let provisioned_units = if profile.allow_provisioned_downsize {
        demanded_units.min(profile.provisioned_database_units.max(1))
    } else {
        profile.provisioned_database_units.max(1)
    };
    let database_request_cost =
        db_requests * variable_share + profile.database_minimum_monthly_charge * sample_share;
    let database_capacity_cost = profile.database_provisioned_unit_per_month
        * provisioned_units as f64
        * sample_share
        * fixed_share;
    let database_storage_cost = resources.peak_storage_bytes as f64 / 1_073_741_824.0
        * profile.database_storage_per_gb_month
        * sample_share;
    let tenant_contention_cost = report.request_count as f64 / 1_000.0
        * profile.tenant_contention_cost_per_thousand_requests
        * profile.tenant_noisy_neighbor_multiplier
        * profile.tenant_count.saturating_sub(1) as f64;
    let provider_unit_cost = profile.provider_per_thousand_calls / 1_000.0;
    let provider_cost = ops.provider_invocations as f64 * provider_unit_cost
        + ops.failure_recovery_operations as f64
            * provider_unit_cost
            * profile.retry_cost_multiplier;
    let extra_provider_response_bytes =
        ops.provider_invocations * profile.provider_response_bytes.saturating_sub(1_024);
    let network_cost = (ops
        .total_network_bytes()
        .saturating_add(extra_provider_response_bytes) as f64
        / 1_000_000_000.0)
        * profile.network_per_gb;
    let measured_cpu_seconds = resources.synthetic_cpu_units as f64 / 1_000.0;
    let galx_enabled = report.strategy != ExecutionStrategy::DirectExecution;
    let galx_cpu_seconds = if galx_enabled {
        report.request_count as f64 * profile.galx_cpu_seconds_per_request
    } else {
        0.0
    };
    let serialization_cpu_seconds =
        ops.bytes_serialized as f64 / 1_048_576.0 * profile.serialization_cpu_seconds_per_mb;
    let compute_cost =
        (measured_cpu_seconds + serialization_cpu_seconds) * profile.cpu_per_core_hour / 3_600.0;
    let measured_memory_gb_hours =
        resources.memory_time_byte_ticks as f64 * 0.01 / 3_600.0 / 1_073_741_824.0;
    let galx_memory_gb_hours = if galx_enabled {
        report.request_count as f64 * profile.galx_memory_mb_per_request / 1_024.0
            * (profile.galx_memory_seconds_per_request / 3_600.0)
    } else {
        0.0
    };
    let memory_cost = measured_memory_gb_hours * profile.memory_gb_hour;
    let object_storage_cost = resources.peak_storage_bytes as f64 / 1_073_741_824.0
        * profile.persistent_storage_per_gb_month
        * sample_share
        + ops.object_storage_writes as f64 * profile.persistent_storage_per_gb_month / 1_000_000.0;
    let object_storage_cost = object_storage_cost
        + ops.object_storage_writes as f64
            * profile.persistent_storage_per_gb_month
            * (profile.object_storage_write_amplification - 1.0)
            / 1_000_000.0;
    let connection_cost = report.request_count as f64 * profile.connection_per_thousand / 1_000.0;
    let galx_overhead = if galx_enabled {
        profile.galx_fixed_monthly_overhead * sample_share
            + galx_cpu_seconds * profile.cpu_per_core_hour / 3_600.0
            + galx_memory_gb_hours * profile.memory_gb_hour
    } else {
        0.0
    };
    let total = database_request_cost
        + database_capacity_cost
        + database_storage_cost
        + tenant_contention_cost
        + provider_cost
        + network_cost
        + compute_cost
        + memory_cost
        + object_storage_cost
        + connection_cost
        + galx_overhead;
    let measured_rate = report.performance.throughput_per_100_ticks;
    InfrastructureBill {
        database_request_cost,
        database_capacity_cost,
        database_storage_cost,
        tenant_contention_cost,
        provider_cost,
        network_cost,
        compute_cost,
        memory_cost,
        object_storage_cost,
        connection_cost,
        galx_overhead,
        total,
        estimated_database_ops_per_second: db_ops_per_second,
        provisioned_capacity_units: provisioned_units,
        database_capacity_saturated: db_ops_per_second
            > profile.database_ops_per_second_per_unit * provisioned_units as f64,
        provider_rate_saturated: measured_rate > profile.provider_rate_limit_per_second as f64,
        provider_concurrency_saturated: resources.peak_concurrency as u64
            > profile.provider_concurrency_limit,
        provider_latency_ms_assumption: profile.provider_latency_ms,
    }
}

impl SimulationEngine {
    pub fn run_commission11_study(seed: u64, request_count: usize) -> Commission11StudyReport {
        let base_profile = SyntheticInfrastructureProfile::default();
        let cost_model = SyntheticCostModel::default();
        let populations = standard_populations();
        let mut benchmarks = Vec::new();
        let mut sensitivity = Vec::new();

        for (population_index, population) in populations.iter().enumerate() {
            let requests =
                materialize_population(population, request_count, seed + population_index as u64);
            let failures = FaultInjectionConfig {
                enabled: population.failure_retry_rate > 0.0,
                provider_timeout_rate: population.failure_retry_rate,
                ..Default::default()
            };
            let run = |strategy, requests: Vec<SyntheticRequest>| {
                SimulationEngine::run_experiment_with_requests(
                    &population.name,
                    strategy,
                    WorkloadPattern::Mixed,
                    seed + population_index as u64,
                    requests,
                    &cost_model,
                    ResourceLimits::default(),
                    failures.clone(),
                    None,
                    None,
                )
                .0
            };
            let direct = run(ExecutionStrategy::DirectExecution, requests.clone());
            let joyride = run(ExecutionStrategy::JoyRideOnly, requests.clone());
            let single_flight = run(ExecutionStrategy::SingleFlightOnly, requests.clone());
            let joy_sf = run(ExecutionStrategy::JoyRideSingleFlightOnly, requests.clone());
            let broccoli = run(ExecutionStrategy::BroccoliDbOnly, requests.clone());
            let cas = run(ExecutionStrategy::CasOnly, requests.clone());
            let full = run(ExecutionStrategy::FullGalx, requests.clone());
            let adaptive = run(ExecutionStrategy::AdaptiveGalx, requests);
            let mut population_profile = base_profile.clone();
            population_profile.provider_per_thousand_calls *= population.provider_cost_multiplier;
            configure_tenant_contention(&mut population_profile, population);
            let direct_bill = bill_report(&direct, &population_profile);
            let full_bill = bill_report(&full, &population_profile);
            let ablations = [
                ("direct", bill_report(&direct, &population_profile)),
                ("joyride_only", bill_report(&joyride, &population_profile)),
                (
                    "single_flight_only",
                    bill_report(&single_flight, &population_profile),
                ),
                (
                    "joyride_single_flight",
                    bill_report(&joy_sf, &population_profile),
                ),
                ("broccoli_db", bill_report(&broccoli, &population_profile)),
                ("cas", bill_report(&cas, &population_profile)),
                ("full_galx", full_bill.clone()),
            ];
            let (static_best_strategy, static_best) = ablations
                .iter()
                .min_by(|left, right| left.1.total.total_cmp(&right.1.total))
                .map(|(name, bill)| ((*name).to_string(), bill.clone()))
                .unwrap_or_else(|| ("direct".into(), bill_report(&direct, &population_profile)));
            let overlap_attribution =
                matched_mechanism_overlaps(&population.name, &joyride, &single_flight, &joy_sf);
            benchmarks.push(BenchmarkReconstruction {
                workload: population.name.clone(),
                population: population.clone(),
                request_count,
                direct_provider_calls: direct.operations.provider_invocations,
                joyride_only_provider_calls: joyride.operations.provider_invocations,
                single_flight_only_provider_calls: single_flight.operations.provider_invocations,
                joyride_single_flight_provider_calls: joy_sf.operations.provider_invocations,
                broccoli_db_provider_calls: broccoli.operations.provider_invocations,
                cas_provider_calls: cas.operations.provider_invocations,
                full_provider_calls: full.operations.provider_invocations,
                adaptive_provider_calls: adaptive.operations.provider_invocations,
                direct_database_operations: direct.operations.total_database_operations(),
                full_database_operations: full.operations.total_database_operations(),
                direct_p95_latency_ticks: direct.performance.p95_latency_ticks,
                full_p95_latency_ticks: full.performance.p95_latency_ticks,
                direct: direct_bill,
                joyride_only: bill_report(&joyride, &population_profile),
                single_flight_only: bill_report(&single_flight, &population_profile),
                joyride_single_flight: bill_report(&joy_sf, &population_profile),
                broccoli_db: bill_report(&broccoli, &population_profile),
                cas: bill_report(&cas, &population_profile),
                full_galx: full_bill,
                adaptive: bill_report(&adaptive, &population_profile),
                static_best_strategy,
                static_best,
                overlap_attribution,
            });

            for billing_model in [
                BillingModel::RequestBased,
                BillingModel::Provisioned,
                BillingModel::Hybrid,
            ] {
                for units in [1, 4, 16] {
                    for provider_multiplier in [0.25, 1.0, 4.0] {
                        for allow_downsize in [false, true] {
                            let mut profile = base_profile.clone();
                            profile.billing_model = billing_model;
                            profile.provisioned_database_units = units;
                            profile.allow_provisioned_downsize = allow_downsize;
                            profile.provider_per_thousand_calls *=
                                population.provider_cost_multiplier * provider_multiplier;
                            configure_tenant_contention(&mut profile, population);
                            let a = bill_report(&direct, &profile);
                            let b = bill_report(&full, &profile);
                            let db_ratio =
                                safe_reduction_ratio(a.database_total(), b.database_total());
                            let other_ratio = safe_reduction_ratio(
                                a.non_database_total_before_galx_overhead(),
                                b.non_database_total_before_galx_overhead(),
                            );
                            let net = a.total - b.total;
                            for database_share in [0.25, 0.50, 0.75] {
                                let database_spend = 100_000.0 * database_share;
                                let other_spend = 100_000.0 - database_spend;
                                let gross_db = (database_spend * db_ratio)
                                    .min(database_spend * DB_ADDRESSABLE_CAP);
                                let gross_other = other_spend * other_ratio;
                                sensitivity.push(SensitivityPoint {
                                    workload: population.name.clone(),
                                    billing_model,
                                    provisioned_units: units,
                                    allow_provisioned_downsize: allow_downsize,
                                    provider_price_multiplier: provider_multiplier,
                                    database_spend_share: database_share,
                                    direct_bill: a.total,
                                    galx_bill: b.total,
                                    net_savings: net,
                                    database_bill_savings_ratio: db_ratio,
                                    hypothetical_database_spend: database_spend,
                                    hypothetical_gross_database_savings: gross_db,
                                    hypothetical_gross_other_savings: gross_other,
                                    hypothetical_net_savings: gross_db + gross_other
                                        - monthly_overhead_assumption(&base_profile),
                                    positive: net > 0.0,
                                    database_saturated: b.database_capacity_saturated,
                                    provider_saturated: b.provider_rate_saturated
                                        || b.provider_concurrency_saturated,
                                });
                            }
                        }
                    }
                }
            }
        }

        // Re-run the original Commission 10 Mixed workload without population transforms.
        let mut legacy_mixed_requests =
            WorkloadGenerator::generate(WorkloadPattern::Mixed, request_count, seed, 1);
        legacy_mixed_requests.sort_by_key(|request| request.arrival_tick);
        let legacy_run = |strategy, requests: Vec<SyntheticRequest>| {
            SimulationEngine::run_experiment_with_requests(
                "commission10_mixed_reconstruction",
                strategy,
                WorkloadPattern::Mixed,
                seed,
                requests,
                &cost_model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                None,
                None,
            )
            .0
        };
        let legacy_direct = legacy_run(
            ExecutionStrategy::DirectExecution,
            legacy_mixed_requests.clone(),
        );
        let legacy_joyride = legacy_run(
            ExecutionStrategy::JoyRideOnly,
            legacy_mixed_requests.clone(),
        );
        let legacy_single_flight = legacy_run(
            ExecutionStrategy::SingleFlightOnly,
            legacy_mixed_requests.clone(),
        );
        let legacy_joy_sf = legacy_run(
            ExecutionStrategy::JoyRideSingleFlightOnly,
            legacy_mixed_requests.clone(),
        );
        let legacy_broccoli = legacy_run(
            ExecutionStrategy::BroccoliDbOnly,
            legacy_mixed_requests.clone(),
        );
        let legacy_cas = legacy_run(ExecutionStrategy::CasOnly, legacy_mixed_requests.clone());
        let legacy_full = legacy_run(ExecutionStrategy::FullGalx, legacy_mixed_requests.clone());
        let legacy_adaptive = legacy_run(ExecutionStrategy::AdaptiveGalx, legacy_mixed_requests);
        let selected_economic_bills = Some((
            bill_report(&legacy_direct, &base_profile),
            bill_report(&legacy_full, &base_profile),
        ));
        let legacy_ablation_bills = [
            ("direct", bill_report(&legacy_direct, &base_profile)),
            ("joyride_only", bill_report(&legacy_joyride, &base_profile)),
            (
                "single_flight_only",
                bill_report(&legacy_single_flight, &base_profile),
            ),
            (
                "joyride_single_flight",
                bill_report(&legacy_joy_sf, &base_profile),
            ),
            ("broccoli_db", bill_report(&legacy_broccoli, &base_profile)),
            ("cas", bill_report(&legacy_cas, &base_profile)),
            ("full_galx", bill_report(&legacy_full, &base_profile)),
        ];
        let (legacy_static_best_strategy, legacy_static_best) = legacy_ablation_bills
            .iter()
            .min_by(|left, right| left.1.total.total_cmp(&right.1.total))
            .map(|(name, bill)| ((*name).to_string(), bill.clone()))
            .unwrap_or_else(|| ("direct".into(), bill_report(&legacy_direct, &base_profile)));
        let legacy_overlap_attribution = matched_mechanism_overlaps(
            "commission10_mixed_seeded_reconstruction",
            &legacy_joyride,
            &legacy_single_flight,
            &legacy_joy_sf,
        );
        benchmarks.push(BenchmarkReconstruction {
            workload: "commission10_mixed_seeded_reconstruction".into(),
            population: SyntheticWorkloadPopulation {
                name: "original_workload_generator".into(),
                ..Default::default()
            },
            request_count,
            direct: bill_report(&legacy_direct, &base_profile),
            joyride_only: bill_report(&legacy_joyride, &base_profile),
            single_flight_only: bill_report(&legacy_single_flight, &base_profile),
            joyride_single_flight: bill_report(&legacy_joy_sf, &base_profile),
            broccoli_db: bill_report(&legacy_broccoli, &base_profile),
            cas: bill_report(&legacy_cas, &base_profile),
            full_galx: bill_report(&legacy_full, &base_profile),
            adaptive: bill_report(&legacy_adaptive, &base_profile),
            static_best_strategy: legacy_static_best_strategy,
            static_best: legacy_static_best,
            overlap_attribution: legacy_overlap_attribution,
            direct_provider_calls: legacy_direct.operations.provider_invocations,
            joyride_only_provider_calls: legacy_joyride.operations.provider_invocations,
            single_flight_only_provider_calls: legacy_single_flight.operations.provider_invocations,
            joyride_single_flight_provider_calls: legacy_joy_sf.operations.provider_invocations,
            broccoli_db_provider_calls: legacy_broccoli.operations.provider_invocations,
            cas_provider_calls: legacy_cas.operations.provider_invocations,
            full_provider_calls: legacy_full.operations.provider_invocations,
            adaptive_provider_calls: legacy_adaptive.operations.provider_invocations,
            direct_database_operations: legacy_direct.operations.total_database_operations(),
            full_database_operations: legacy_full.operations.total_database_operations(),
            direct_p95_latency_ticks: legacy_direct.performance.p95_latency_ticks,
            full_p95_latency_ticks: legacy_full.performance.p95_latency_ticks,
        });

        let (direct_bill, full_bill) = selected_economic_bills.unwrap_or_default();
        let modeled_db_ratio =
            safe_reduction_ratio(direct_bill.database_total(), full_bill.database_total());
        let modeled_other_ratio = safe_reduction_ratio(
            direct_bill.non_database_total_before_galx_overhead(),
            full_bill.non_database_total_before_galx_overhead(),
        );
        let database_spend = 50_000.0;
        let other_spend = 50_000.0;
        let eligible_cap = database_spend * DB_ADDRESSABLE_CAP;
        let gross_db = (database_spend * modeled_db_ratio)
            .max(0.0)
            .min(eligible_cap);
        let gross_other = (other_spend * modeled_other_ratio).max(0.0);
        let monthly_galx_overhead = monthly_overhead_assumption(&base_profile);
        let economic_envelope = EconomicEnvelope {
            total_hypothetical_spend: 100_000.0,
            database_spend,
            other_spend,
            maximum_galx_addressable_database_spend: eligible_cap,
            unresolved_database_waste_low: database_spend * DB_UNRESOLVED_LOW,
            unresolved_database_waste_high: database_spend * DB_UNRESOLVED_HIGH,
            modeled_database_bill_reduction_ratio: modeled_db_ratio,
            modeled_other_bill_reduction_ratio: modeled_other_ratio,
            gross_database_savings: gross_db,
            gross_other_infrastructure_savings: gross_other,
            galx_monthly_overhead_assumption: monthly_galx_overhead,
            net_total_savings: gross_db + gross_other - monthly_galx_overhead,
            supported_addressable_share_of_database_pct: if database_spend > 0.0 {
                gross_db / database_spend * 100.0
            } else {
                0.0
            },
        };

        let transition_scenario = TransitionScenario {
            kind: TransitionKind::RepetitiveToUniform,
            phase1_workload: WorkloadPattern::HighlyRepetitive,
            phase1_requests: request_count / 2,
            phase2_workload: WorkloadPattern::UniformRandom,
            phase2_requests: request_count.saturating_sub(request_count / 2),
            transition_window_requests: 0,
            seed,
        };
        let transition_report = SimulationEngine::run_composition_transition_experiment(
            &transition_scenario,
            &cost_model,
            20,
        );
        let mut transition_reconstruction: Vec<_> = transition_report
            .fixed_reports
            .iter()
            .map(|report| TransitionReconstruction {
                transition: TransitionKind::RepetitiveToUniform,
                configuration: report.strategy.name().to_string(),
                policy: None,
                synthetic_bill: bill_report(report, &base_profile).total,
                adaptation_delay_requests: None,
                commission10_cost_before_adaptation_units: None,
                commission10_missed_optimization_cost_units: None,
            })
            .collect();
        for policy_run in &transition_report.policy_runs {
            let modeled_bill = policy_run
                .segment_reports
                .iter()
                .map(|report| bill_report(report, &base_profile).total)
                .sum();
            transition_reconstruction.push(TransitionReconstruction {
                transition: TransitionKind::RepetitiveToUniform,
                configuration: format!("{:?}", policy_run.policy),
                policy: Some(policy_run.policy),
                synthetic_bill: modeled_bill,
                adaptation_delay_requests: policy_run
                    .transition_metrics
                    .as_ref()
                    .map(|metrics| metrics.adaptation_delay_requests),
                commission10_cost_before_adaptation_units: policy_run
                    .transition_metrics
                    .as_ref()
                    .map(|metrics| metrics.cost_before_adaptation),
                commission10_missed_optimization_cost_units: policy_run
                    .transition_metrics
                    .as_ref()
                    .map(|metrics| metrics.missed_optimization_cost),
            });
        }

        Commission11StudyReport {
            scope: "Deterministic synthetic benchmarks and provider-neutral price/capacity assumptions; not production telemetry or vendor pricing.".into(),
            seed,
            request_count,
            base_profile,
            benchmarks,
            sensitivity,
            transition_reconstruction,
            mechanism_correctness: SimulationEngine::run_mechanism_correctness_suite(),
            economic_envelope,
            caveats: vec![
                "Provider latency, rate limit, concurrency, response-size, and database capacity are reported as configured assumptions and saturation estimates; the legacy discrete-event scheduler is not a cloud-service emulator.".into(),
                "The $100,000 spend allocation is a hypothetical envelope. Applying simulated reduction ratios to it is a modeled projection, not a forecast or observed bill reduction.".into(),
                "Memory-time, storage retention, and monthly overhead are converted using explicit synthetic calibration coefficients; substitute measured deployment telemetry before a pilot.".into(),
                "Workload population points are designed parameter samples, not estimates of industry workload prevalence.".into(),
            ],
        }
    }
}

fn safe_reduction_ratio(baseline: f64, optimized: f64) -> f64 {
    if baseline <= 0.0 {
        0.0
    } else {
        ((baseline - optimized) / baseline).clamp(0.0, 1.0)
    }
}

fn matched_mechanism_overlaps(
    workload: &str,
    joyride: &SimulationReport,
    single_flight: &SimulationReport,
    combined: &SimulationReport,
) -> Vec<CausalTraceRecord> {
    let avoided_ids = |report: &SimulationReport| -> BTreeSet<String> {
        report
            .causal_trace
            .iter()
            .filter(|event| event.operation == CausalOperation::ProviderAvoided)
            .map(|event| event.request_id.clone())
            .collect()
    };
    let joyride_avoided = avoided_ids(joyride);
    let single_flight_avoided = avoided_ids(single_flight);
    let combined_avoided = avoided_ids(combined);
    let combined_cache_hits: BTreeSet<_> = combined
        .causal_trace
        .iter()
        .filter(|event| event.operation == CausalOperation::CacheHit)
        .map(|event| event.request_id.as_str())
        .collect();
    let combined_waiters: BTreeSet<_> = combined
        .causal_trace
        .iter()
        .filter(|event| event.operation == CausalOperation::SingleFlightWaiter)
        .map(|event| event.request_id.as_str())
        .collect();
    joyride_avoided
        .intersection(&single_flight_avoided)
        .filter_map(|request_id| {
            let metadata = joyride
                .causal_trace
                .iter()
                .find(|event| event.request_id == *request_id)?;
            let combined_owner = if !combined_avoided.contains(request_id) {
                "neither mechanism in the combined replay".to_string()
            } else if combined_cache_hits.contains(request_id.as_str()) {
                "JoyRide".to_string()
            } else if combined_waiters.contains(request_id.as_str()) {
                "Single-flight".to_string()
            } else {
                "combined replay (mechanism detail unavailable)".to_string()
            };
            Some(CausalTraceRecord {
                request_id: request_id.clone(),
                tenant_id: metadata.tenant_id.clone(),
                execution_identity: metadata.execution_identity.clone(),
                tick: metadata.tick,
                operation: CausalOperation::MechanismOverlap,
                treatment: OperationTreatment::Overlap,
                quantity: 1,
                causal_group: None,
                explanation: format!(
                    "Matched standalone replays show both JoyRide and Single-flight avoiding this provider attempt. The combined replay attributes its avoided attempt to {combined_owner}; this counterfactual overlap record is not added to operation totals. Workload: {workload}."
                ),
            })
        })
        .collect()
}

fn monthly_overhead_assumption(profile: &SyntheticInfrastructureProfile) -> f64 {
    profile.galx_fixed_monthly_overhead
        + profile.galx_cpu_seconds_per_request * profile.cpu_per_core_hour / 3_600.0
            * profile.reference_monthly_requests as f64
        + profile.galx_memory_mb_per_request / 1_024.0
            * profile.memory_gb_hour
            * (profile.galx_memory_seconds_per_request / 3_600.0)
            * profile.reference_monthly_requests as f64
}

fn configure_tenant_contention(
    profile: &mut SyntheticInfrastructureProfile,
    population: &SyntheticWorkloadPopulation,
) {
    let assigned_buckets = ((1.0 - population.tenant_concentration) * 4.0).round() as u64 + 1;
    profile.tenant_count = if population.tenant_concentration >= 1.0 {
        1
    } else {
        assigned_buckets + 1
    };
    profile.tenant_noisy_neighbor_multiplier = 1.0
        + profile.tenant_count.saturating_sub(1) as f64 * 0.08
        + population.tenant_concentration * 0.04;
}

fn standard_populations() -> Vec<SyntheticWorkloadPopulation> {
    vec![
        SyntheticWorkloadPopulation {
            name: "cold_unique".into(),
            key_reuse: 0.0,
            tenant_concentration: 0.2,
            ..Default::default()
        },
        SyntheticWorkloadPopulation {
            name: "repetitive_midpoint".into(),
            key_reuse: 0.90,
            tenant_concentration: 0.8,
            ..Default::default()
        },
        SyntheticWorkloadPopulation {
            name: "burst_large_payload".into(),
            key_reuse: 0.55,
            arrival_interval_multiplier: 0.35,
            concurrency_multiplier: 2.5,
            payload_multiplier: 5.0,
            ..Default::default()
        },
        SyntheticWorkloadPopulation {
            name: "multi_tenant_write_heavy".into(),
            key_reuse: 0.65,
            tenant_concentration: 0.35,
            read_write_ratio: 0.30,
            ..Default::default()
        },
        SyntheticWorkloadPopulation {
            name: "provider_expensive_faulted".into(),
            key_reuse: 0.75,
            provider_cost_multiplier: 4.0,
            failure_retry_rate: 0.08,
            ..Default::default()
        },
        SyntheticWorkloadPopulation {
            name: "phase_transition".into(),
            key_reuse: 0.80,
            transition_fraction: 0.50,
            ..Default::default()
        },
    ]
}

pub fn materialize_population(
    population: &SyntheticWorkloadPopulation,
    count: usize,
    seed: u64,
) -> Vec<SyntheticRequest> {
    let tenant_count = ((1.0 - population.tenant_concentration) * 4.0).round() as usize + 1;
    let mut requests =
        WorkloadGenerator::generate(WorkloadPattern::Mixed, count, seed, tenant_count.max(1));
    let unique_keys = ((1.0 - population.key_reuse) * count as f64)
        .ceil()
        .max(1.0) as usize;
    let transition_start = (count as f64 * (1.0 - population.transition_fraction)).floor() as usize;
    let mut ticks = Vec::with_capacity(count);
    for (index, request) in requests.iter_mut().enumerate() {
        let base_tick = request.arrival_tick as f64 * population.arrival_interval_multiplier
            / population.concurrency_multiplier;
        let tick = base_tick.round().max(1.0) as u64;
        ticks.push(tick);
        request.arrival_tick = tick;
        if index >= transition_start && population.transition_fraction > 0.0 {
            request.execution_identity = format!("phase2_{index:08}");
        } else {
            request.execution_identity = format!("population_key_{:08}", index % unique_keys);
        }
        request.prompt = format!("Synthetic task {}", request.execution_identity);
        request.payload_bytes = (request.payload_bytes as f64 * population.payload_multiplier)
            .round()
            .max(1.0) as usize;
        let is_dominant_tenant =
            (index as f64 / count.max(1) as f64) < population.tenant_concentration;
        request.tenant_id = if is_dominant_tenant {
            "tenant_01".into()
        } else {
            format!("tenant_{:02}", 2 + (index % tenant_count.max(1)))
        };
        request.is_side_effecting =
            ((index * 37) % 100) as f64 >= population.read_write_ratio * 100.0;
    }
    // The monotone transform preserves ordering; clamp rounded values to keep the stream ordered.
    let mut last_tick = 0;
    for (request, tick) in requests.iter_mut().zip(ticks) {
        last_tick = last_tick.max(tick);
        request.arrival_tick = last_tick;
    }
    requests
}
