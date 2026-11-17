// [LAYER: UI]
#![allow(unused_imports)]
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use std::collections::{BTreeSet, HashMap};
use tower::ServiceExt;

#[path = "common/acceptance_harness.rs"]
mod acceptance_harness;
use acceptance_harness::{make_evidence, setup_tenant_a};

use galxai::api::build_router;
use galxai::build_default_fabric;
use galxai::domain::{
    Capability, ChatMessage, FabricError, ModelEvidence, NormalizedResult, ProviderKind, RunStatus,
    RunSubmissionRequest, SelectionPolicy, ShardAvailability, UsageRecord, WorkloadPool,
};
use galxai::execution::HeavensFabric;
use galxai::providers::SimulatedFault;

#[test]
fn test_71_commission8_predictive_comparison_is_explainable_and_deterministic() {
    use galxai::{
        ExecutionStrategy, OptimizationMechanism, SimulationEngine, SyntheticCostModel,
        WorkloadPattern,
    };

    let first = SimulationEngine::run_predictive_comparative_experiment(
        WorkloadPattern::HighlyRepetitive,
        8108,
        60,
        &SyntheticCostModel::balanced(),
    );
    let second = SimulationEngine::run_predictive_comparative_experiment(
        WorkloadPattern::HighlyRepetitive,
        8108,
        60,
        &SyntheticCostModel::balanced(),
    );

    assert_eq!(first.reports.len(), 6);
    assert_eq!(
        serde_json::to_vec(&first).unwrap(),
        serde_json::to_vec(&second).unwrap(),
        "identical seed and configuration must produce bit-identical JSON"
    );

    let adaptive = first
        .reports
        .iter()
        .find(|report| report.strategy == ExecutionStrategy::AdaptiveGalx)
        .unwrap();
    assert!(!adaptive.decision_trace.is_empty());
    assert!(adaptive.economics.decision_overhead_cost > 0.0);

    for strategy in [
        ExecutionStrategy::PredictiveEconomic,
        ExecutionStrategy::PredictiveHysteresis,
    ] {
        let report = first
            .reports
            .iter()
            .find(|r| r.strategy == strategy)
            .unwrap();
        assert!(report.workload_classification.is_some());
        assert!(!report.decision_trace.is_empty());
        assert!(report.decision_overhead.total_cpu_units() > 0);
        assert!(report.economics.decision_overhead_cost > 0.0);
        assert!(report
            .decision_trace
            .iter()
            .all(|decision| !decision.explanation.is_empty()));
        for mechanism in [
            OptimizationMechanism::JoyRide,
            OptimizationMechanism::SingleFlight,
            OptimizationMechanism::WriteBuffering,
            OptimizationMechanism::CasDeduplication,
        ] {
            assert!(report
                .decision_trace
                .iter()
                .any(|decision| decision.mechanism == mechanism));
        }
    }
}

#[test]
fn test_72_commission8_direct_execution_bypasses_write_buffering() {
    use galxai::{ExecutionStrategy, SimulationEngine, SyntheticCostModel, WorkloadPattern};

    let direct = SimulationEngine::run_experiment(
        "direct",
        ExecutionStrategy::DirectExecution,
        WorkloadPattern::HighlyRepetitive,
        8109,
        60,
        &SyntheticCostModel::balanced(),
        Default::default(),
        Default::default(),
        None,
    );
    let full = SimulationEngine::run_experiment(
        "full",
        ExecutionStrategy::FullGalx,
        WorkloadPattern::HighlyRepetitive,
        8109,
        60,
        &SyntheticCostModel::balanced(),
        Default::default(),
        Default::default(),
        None,
    );

    assert_eq!(direct.operations.operations_deferred, 0);
    assert!(full.operations.operations_deferred > 0);
    assert!(direct.operations.database_writes > 0);
}

#[test]
fn test_73_commission8_transition_experiment_reports_drift_and_adaptation() {
    use galxai::{
        ExecutionStrategy, SimulationEngine, SyntheticCostModel, TransitionKind,
        TransitionScenario, WorkloadPattern,
    };

    let scenario = TransitionScenario {
        kind: TransitionKind::RepetitiveToUniform,
        phase1_workload: WorkloadPattern::HighlyRepetitive,
        phase1_requests: 60,
        phase2_workload: WorkloadPattern::UniformRandom,
        phase2_requests: 60,
        transition_window_requests: 0,
        seed: 8110,
    };
    let report = SimulationEngine::run_transition_comparative_experiment(
        &scenario,
        &SyntheticCostModel::balanced(),
    );
    assert_eq!(report.transition, Some(TransitionKind::RepetitiveToUniform));
    assert_eq!(report.reports.len(), 6);
    let hysteresis = report
        .reports
        .iter()
        .find(|r| r.strategy == ExecutionStrategy::PredictiveHysteresis)
        .unwrap();
    assert!(hysteresis.workload_classification.is_some());
    assert!(report.transition_metrics.is_some());
}

#[test]
fn test_74_commission9_ablation_is_deterministic_and_accounts_cost_dimensions() {
    use galxai::{
        ExecutionStrategy, MechanismAttributionConfig, SimulationEngine, WorkloadPattern,
    };

    let config = MechanismAttributionConfig {
        scenario_label: "test attribution".into(),
        workload: WorkloadPattern::HighlyRepetitive,
        seed: 9009,
        request_count: 30,
        ..Default::default()
    };
    let first = SimulationEngine::run_mechanism_attribution(config.clone());
    let second = SimulationEngine::run_mechanism_attribution(config);
    assert_eq!(first.reports.len(), 15);
    assert_eq!(
        serde_json::to_vec(&first).unwrap(),
        serde_json::to_vec(&second).unwrap(),
        "same seed and full configuration must reproduce the attribution JSON"
    );
    assert!(first.contributions.iter().all(|item| item.total_cost > 0.0));
    assert_eq!(first.interactions.len(), 8);

    for report in &first.reports {
        assert_eq!(report.request_count, 30);
        assert_eq!(report.seed, 9009);
        assert!(
            (report.cost_breakdown.total() - report.economics.total_synthetic_cost).abs() < 0.001,
            "per-resource cost breakdown must sum to the report total"
        );
    }

    let broccoli = first
        .reports
        .iter()
        .find(|report| report.strategy == ExecutionStrategy::BroccoliDbOnly)
        .unwrap();
    let cas = first
        .reports
        .iter()
        .find(|report| report.strategy == ExecutionStrategy::CasOnly)
        .unwrap();
    assert_eq!(broccoli.operations.hashing_operations, 0);
    assert!(broccoli.operations.buffer_flushes > 0);
    assert!(cas.operations.hashing_operations > 0);
    assert_eq!(cas.operations.buffer_flushes, 0);
}

#[test]
fn test_75_commission9_buffered_writes_count_commits_and_memory_time() {
    use galxai::{
        ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationEngine,
        SyntheticCostModel, WorkloadPattern,
    };

    let limits = ResourceLimits {
        max_memory_bytes: 1024 * 1024,
        ..Default::default()
    };
    let report = SimulationEngine::run_experiment(
        "Commission 9 constrained buffering",
        ExecutionStrategy::BroccoliDbOnly,
        WorkloadPattern::HighlyRepetitive,
        9010,
        50,
        &SyntheticCostModel::balanced(),
        limits,
        FaultInjectionConfig::default(),
        None,
    );
    assert!(report.operations.coalesced_writes > 0);
    assert!(report.operations.database_writes > report.operations.buffer_flushes);
    assert_eq!(
        report.operations.database_commit_operations,
        report.operations.buffer_flushes
    );
    assert!(report.resources.memory_time_byte_ticks > 0);
    assert!(report.operations.max_durability_exposure_ticks > 0);
}

#[test]
fn test_76_commission9_provider_break_even_reconstruction_is_traceable() {
    use galxai::{ExecutionStrategy, SimulationEngine, WorkloadPattern};

    let report =
        SimulationEngine::run_provider_break_even_reconciliation(WorkloadPattern::Mixed, 9011, 20);
    assert_eq!(report.profiles.len(), 4);
    assert_eq!(report.provider_cost_multipliers[0], 0.0);
    assert!(report.provider_cost_multipliers.contains(&0.08));
    assert_eq!(report.profiles[0].request_count, 20);
    assert_eq!(report.profiles[1].request_count, 40);
    assert_eq!(report.profiles[2].request_count, 20);
    assert_eq!(report.profiles[3].request_count, 20);
    for profile in &report.profiles {
        assert_eq!(profile.points.len(), report.provider_cost_multipliers.len());
        for point in &profile.points {
            assert!(point
                .reports
                .iter()
                .all(|run| run.seed == 9011 && run.request_count == profile.request_count));
        }
    }
    assert_eq!(
        report.profiles[0]
            .break_even_by_strategy
            .iter()
            .find(|(strategy, _)| *strategy == ExecutionStrategy::FullGalx)
            .unwrap()
            .1,
        Some(0.0)
    );
}

#[test]
fn test_77_commission10_composition_matrix_is_reproducible_and_charges_decisions() {
    use galxai::{SimulationEngine, SyntheticCostModel};

    let first =
        SimulationEngine::run_composition_study_matrix(10_010, 40, &SyntheticCostModel::balanced());
    let second =
        SimulationEngine::run_composition_study_matrix(10_010, 40, &SyntheticCostModel::balanced());
    assert_eq!(first.experiments.len(), 10);
    assert!(
        serde_json::to_vec(&first).unwrap() == serde_json::to_vec(&second).unwrap(),
        "same seed and configuration must reproduce composition decisions and costs"
    );

    for experiment in &first.experiments {
        assert_eq!(experiment.request_count, 40);
        let adaptive = experiment
            .policy_runs
            .iter()
            .find(|run| run.policy == galxai::CompositionPolicy::AdaptiveComposition)
            .unwrap();
        assert_eq!(adaptive.decisions.len(), 2);
        assert!(adaptive.decision_cost > 0.0);
        assert!(
            (adaptive.decision_cost
                - adaptive
                    .decisions
                    .iter()
                    .map(|decision| decision.decision_cost)
                    .sum::<f64>())
            .abs()
                < 0.001
        );
        assert!(adaptive.decisions.iter().all(|decision| {
            decision.request_start_index < decision.request_end_index
                && decision.explanation.len() > 10
        }));
    }
}

#[test]
fn test_78_commission10_transition_reports_full_run_and_exposes_adaptation_metrics() {
    use galxai::{
        CompositionPolicy, ExecutionStrategy, SimulationEngine, SyntheticCostModel, TransitionKind,
        TransitionScenario, WorkloadPattern,
    };

    let scenario = TransitionScenario {
        kind: TransitionKind::RepetitiveToUniform,
        phase1_workload: WorkloadPattern::HighlyRepetitive,
        phase1_requests: 40,
        phase2_workload: WorkloadPattern::UniformRandom,
        phase2_requests: 40,
        transition_window_requests: 0,
        seed: 10_011,
    };
    let report = SimulationEngine::run_composition_transition_experiment(
        &scenario,
        &SyntheticCostModel::balanced(),
        20,
    );
    assert_eq!(report.request_count, 80);
    assert_eq!(report.transition, Some(TransitionKind::RepetitiveToUniform));
    assert!(report.fixed_reports.iter().any(|run| {
        run.strategy == ExecutionStrategy::JoyRideCas && run.request_count == report.request_count
    }));
    let adaptive = report
        .policy_runs
        .iter()
        .find(|run| run.policy == CompositionPolicy::AdaptiveComposition)
        .unwrap();
    let metrics = adaptive.transition_metrics.as_ref().unwrap();
    assert!(adaptive.decision_cost > 0.0);
    assert!(metrics.detection_delay_requests <= report.request_count);
    assert!(metrics.adaptation_delay_requests <= report.request_count);
    assert_eq!(adaptive.segment_reports.len(), 4);

    let cold_to_hot = TransitionScenario {
        kind: TransitionKind::ColdToHotKeys,
        phase1_workload: WorkloadPattern::UniformRandom,
        phase1_requests: 40,
        phase2_workload: WorkloadPattern::ConcurrentHotKeys,
        phase2_requests: 40,
        transition_window_requests: 0,
        seed: 10_013,
    };
    let (requests, _, transition_index) =
        galxai::TransitionWorkloadGenerator::generate(&cold_to_hot);
    assert!(requests[..transition_index]
        .windows(2)
        .all(|pair| pair[1].arrival_tick.saturating_sub(pair[0].arrival_tick) >= 70));
    let hot_phase = &requests[transition_index..];
    assert!(hot_phase[..12].iter().all(|request| {
        request.arrival_tick == hot_phase[0].arrival_tick
            && request.execution_identity == hot_phase[0].execution_identity
    }));
}

#[test]
fn test_79_commission10_tenant_scoping_uses_partitioned_budgets_and_records_fallbacks() {
    use galxai::{
        CompositionPolicy, ExecutionStrategy, SimulationEngine, SyntheticCostModel, WorkloadPattern,
    };

    let report =
        SimulationEngine::run_tenant_composition_study(10_012, 80, &SyntheticCostModel::balanced());
    let repeated =
        SimulationEngine::run_tenant_composition_study(10_012, 80, &SyntheticCostModel::balanced());
    assert!(serde_json::to_vec(&report).unwrap() == serde_json::to_vec(&repeated).unwrap());
    assert_eq!(report.tenant_count, 2);
    assert!(report.resource_budget_per_tenant > 0);
    assert_eq!(report.per_tenant_runs.len(), 2);
    assert_eq!(
        report.shared_mechanism_run.policy,
        CompositionPolicy::SharedTenantAdmission
    );
    assert!(report
        .shared_mechanism_run
        .segment_reports
        .iter()
        .all(|segment| segment.strategy == ExecutionStrategy::TenantScopedComposition));
    assert_eq!(report.shared_mechanism_admissions.len(), 2);
    assert!(report.shared_mechanism_admissions.iter().any(|admission| {
        admission.workload_profile == WorkloadPattern::HighChurn
            && admission.selected_strategy == ExecutionStrategy::DirectExecution
    }));
    assert!(report.shared_mechanism_admissions.iter().any(|admission| {
        admission.workload_profile == WorkloadPattern::HighlyRepetitive
            && admission.selected_strategy == ExecutionStrategy::JoyRideSingleFlightBroccoliDb
    }));
    assert!(report.per_tenant_runs.iter().all(|(_, run)| {
        run.policy == CompositionPolicy::TenantScopedComposition
            && !run.decisions.is_empty()
            && run.decisions.iter().all(|decision| {
                !decision.explanation.is_empty() && decision.selected_mechanisms.len() <= 4
            })
    }));
    assert!(report.cross_tenant_isolation_note.contains("not simulated"));
}

#[test]
fn test_80_commission10_broccolidb_and_cas_correctness_suite_passes() {
    use galxai::SimulationEngine;

    let report = SimulationEngine::run_mechanism_correctness_suite();
    assert!(report.synthetic_only);
    assert!(report.all_checks_passed);
    assert!(report.broccoli_db.read_through_pending_write);
    assert!(report.broccoli_db.write_coalescing_preserves_latest);
    assert!(report.broccoli_db.flush_ordering_preserves_sequence);
    assert!(report.broccoli_db.crash_replay_restores_latest);
    assert!(report.broccoli_db.duplicate_flush_prevented);
    assert!(report.broccoli_db.failed_flush_is_atomic);
    assert!(report.cas.retrieval_round_trip);
    assert!(report.cas.integrity_mismatch_detected);
    assert!(report.cas.tenant_isolation_preserved);
    assert!(report.cas.orphan_retrievable_before_gc);
    assert!(report.cas.gc_removed_orphan);
    assert!(report.cas.failed_gc_is_atomic);
    assert_eq!(report.cas.reference_interleaving_count, 5);
    assert!(report
        .limitations
        .iter()
        .any(|note| note.contains("not a production persistence integration")));
}

#[test]
fn test_81_commission11_causal_trace_matches_request_and_provider_avoidance_accounting() {
    use galxai::{
        ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationEngine,
        SyntheticCostModel, WorkloadPattern,
    };

    let report = SimulationEngine::run_experiment(
        "commission11_trace_regression",
        ExecutionStrategy::FullGalx,
        WorkloadPattern::HighlyRepetitive,
        11_001,
        80,
        &SyntheticCostModel::balanced(),
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        None,
    );
    let accepted = report
        .causal_trace
        .iter()
        .filter(|event| event.operation == galxai::CausalOperation::RequestAccepted)
        .count();
    let avoided = report
        .causal_trace
        .iter()
        .filter(|event| event.operation == galxai::CausalOperation::ProviderAvoided)
        .count() as u64;
    assert_eq!(accepted, report.request_count);
    assert_eq!(avoided, report.operations.gross_operations_avoided);
    assert!(report
        .causal_trace
        .iter()
        .any(|event| event.operation == galxai::CausalOperation::CacheHit));
    assert!(report
        .causal_trace
        .iter()
        .any(|event| event.operation == galxai::CausalOperation::WriteFlush));
    assert!(report
        .causal_trace
        .iter()
        .filter(|event| event.operation == galxai::CausalOperation::ProviderAvoided)
        .all(|event| !event.explanation.is_empty()));
}

#[test]
fn test_82_commission11_billing_models_distinguish_logical_savings_from_bill_reductions() {
    use galxai::{
        bill_report, BillingModel, ExecutionStrategy, FaultInjectionConfig, ResourceLimits,
        SimulationEngine, SyntheticCostModel, SyntheticInfrastructureProfile, WorkloadPattern,
    };

    let direct = SimulationEngine::run_experiment(
        "commission11_direct",
        ExecutionStrategy::DirectExecution,
        WorkloadPattern::HighlyRepetitive,
        11_002,
        80,
        &SyntheticCostModel::balanced(),
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        None,
    );
    let galx = SimulationEngine::run_experiment(
        "commission11_full",
        ExecutionStrategy::FullGalx,
        WorkloadPattern::HighlyRepetitive,
        11_002,
        80,
        &SyntheticCostModel::balanced(),
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        None,
    );
    assert!(galx.operations.provider_invocations < direct.operations.provider_invocations);

    let request_profile = SyntheticInfrastructureProfile {
        billing_model: BillingModel::RequestBased,
        ..Default::default()
    };
    let request_direct = bill_report(&direct, &request_profile);
    let request_galx = bill_report(&galx, &request_profile);
    assert!(request_galx.provider_cost < request_direct.provider_cost);

    let provisioned_profile = SyntheticInfrastructureProfile {
        billing_model: BillingModel::Provisioned,
        allow_provisioned_downsize: false,
        ..Default::default()
    };
    let provisioned_direct = bill_report(&direct, &provisioned_profile);
    let provisioned_galx = bill_report(&galx, &provisioned_profile);
    assert_eq!(
        provisioned_galx.database_capacity_cost,
        provisioned_direct.database_capacity_cost
    );
    assert!(request_profile.validate().is_ok());
}

#[test]
fn test_83_commission11_population_and_hypothetical_spend_bounds_are_explicit() {
    use galxai::{
        materialize_population, BillingModel, SimulationEngine, SyntheticWorkloadPopulation,
    };

    let population = SyntheticWorkloadPopulation {
        name: "reproducible_phase_mix".into(),
        key_reuse: 0.75,
        transition_fraction: 0.25,
        payload_multiplier: 2.0,
        ..Default::default()
    };
    assert_eq!(
        materialize_population(&population, 40, 11_003),
        materialize_population(&population, 40, 11_003)
    );

    let report = SimulationEngine::run_commission11_study(11_004, 100);
    assert_eq!(report.benchmarks.len(), 7);
    assert!(report
        .benchmarks
        .iter()
        .all(|benchmark| benchmark.static_best_strategy != "adaptive"));
    assert!(!report.benchmarks[1].overlap_attribution.is_empty());
    assert!(report.benchmarks[1]
        .overlap_attribution
        .iter()
        .all(|event| {
            event.operation == galxai::CausalOperation::MechanismOverlap
                && event.treatment == galxai::OperationTreatment::Overlap
                && event.quantity == 1
        }));
    assert_eq!(report.sensitivity.len(), 6 * 3 * 3 * 3 * 2 * 3);
    let envelope = report.economic_envelope;
    assert_eq!(envelope.total_hypothetical_spend, 100_000.0);
    assert_eq!(envelope.database_spend, 50_000.0);
    assert_eq!(envelope.other_spend, 50_000.0);
    assert_eq!(envelope.maximum_galx_addressable_database_spend, 22_500.0);
    assert_eq!(envelope.unresolved_database_waste_low, 4_000.0);
    assert_eq!(envelope.unresolved_database_waste_high, 7_500.0);
    assert!(envelope.gross_database_savings <= 22_500.0);
    assert!(report
        .sensitivity
        .iter()
        .any(|point| point.billing_model == BillingModel::RequestBased));
    assert!(report
        .sensitivity
        .iter()
        .any(|point| point.billing_model == BillingModel::Provisioned));
    assert!(report
        .sensitivity
        .iter()
        .any(|point| point.database_spend_share == 0.25));
    assert!(report
        .sensitivity
        .iter()
        .any(|point| point.allow_provisioned_downsize));
    assert!(report
        .sensitivity
        .iter()
        .any(|point| !point.allow_provisioned_downsize));
    assert!(report
        .caveats
        .iter()
        .any(|caveat| caveat.contains("not a forecast")));
}

#[test]
fn test_84_commission12_provider_queue_is_bounded_deterministic_and_retries_are_charged() {
    use galxai::{simulate_provider_execution, CandidateProviderRequest, ProviderExecutionProfile};

    let mut profile = ProviderExecutionProfile {
        max_concurrency: 2,
        max_requests_per_minute: 600,
        median_service_latency_ms: 400,
        latency_jitter_ms: 0,
        provider_timeout_ms: 1_000,
        client_queue_timeout_ms: 3_000,
        tokens_per_second: 1_000,
        throttle_probability: 0.0,
        partial_failure_probability: 0.0,
        max_retries: 1,
        retry_backoff_ms: 50,
    };
    let requests: Vec<_> = (0..8)
        .map(|index| CandidateProviderRequest {
            request_id: format!("req_{index}"),
            tenant_pseudonym: format!("tenant_{}", index % 2),
            arrival_ms: 0,
            input_tokens: 10,
            output_tokens: 20,
        })
        .collect();
    let (bounded, trace) = simulate_provider_execution(&requests, &profile, 2.0, 10.0, 12_004);
    let (repeat, repeat_trace) =
        simulate_provider_execution(&requests, &profile, 2.0, 10.0, 12_004);
    assert_eq!(bounded, repeat);
    assert_eq!(trace, repeat_trace);
    assert_eq!(bounded.attempts_started, 8);
    assert_eq!(bounded.successful_requests, 8);
    assert!(bounded.peak_in_flight <= profile.max_concurrency);
    assert!(bounded.queue_wait_total_ms > 0);
    assert_eq!(bounded.requests_by_tenant_pseudonym.len(), 2);
    assert!(bounded.latency_p99_ms >= bounded.latency_p50_ms);

    profile.throttle_probability = 1.0;
    profile.max_requests_per_minute = 6_000;
    let (retried, _) = simulate_provider_execution(&requests[..2], &profile, 2.0, 10.0, 12_005);
    assert_eq!(retried.attempts_started, 4);
    assert_eq!(retried.retries, 2);
    assert_eq!(retried.throttles, 4);
    assert_eq!(retried.failed_requests, 2);
    assert!(retried.retry_cost_usd > 0.0);
    assert!(retried.provider_cost_usd >= retried.retry_cost_usd);
}

#[test]
fn test_85_commission12_selects_the_small_candidate_and_preserves_direct_bypass() {
    use galxai::{run_commission12_study, Commission12Profile};

    let profile = Commission12Profile::default();
    assert!(profile.validate().is_ok());
    let report = run_commission12_study(12_006, 24);
    assert!(report.synthetic_only);
    assert_eq!(report.scenarios.len(), 9);
    assert!(!report.provider_execution_trace.is_empty());
    assert!(report.thresholds.established_before_results);
    assert!(report
        .scenarios
        .iter()
        .all(|scenario| scenario.runs.len() == 6));
    assert!(report
        .scenarios
        .iter()
        .all(|scenario| !scenario.selected_configuration.starts_with("E_")));
    for workload in ["cold_unique", "high_churn"] {
        let scenario = report
            .scenarios
            .iter()
            .find(|scenario| scenario.name == workload)
            .unwrap();
        assert!(scenario.direct_remains_best);
        let selective = scenario
            .runs
            .iter()
            .find(|run| run.configuration.starts_with("F_"))
            .unwrap();
        assert_eq!(selective.direct_bypass_requests, 24);
    }
    assert_eq!(report.hypothetical_spend_envelope.total_usd, 100_000.0);
    assert_eq!(
        report
            .hypothetical_spend_envelope
            .maximum_hypothesized_database_coverage_usd,
        22_500.0
    );
    assert_eq!(
        report.hypothetical_spend_envelope.unresolved_waste_low_usd,
        4_000.0
    );
    assert_eq!(
        report.hypothetical_spend_envelope.unresolved_waste_high_usd,
        7_500.0
    );
    assert_eq!(
        report
            .hypothetical_spend_envelope
            .realized_savings_claimed_usd,
        0.0
    );
    let json = serde_json::to_string(&report.representative_replay_schema).unwrap();
    assert!(!json.contains("prompt"));
    assert!(!json.contains("Synthetic task"));
}
