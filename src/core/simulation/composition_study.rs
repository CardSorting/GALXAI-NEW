// [LAYER: CORE]
//! Workload-aware composition selection, transition evaluation, and tenant studies.

use std::collections::HashMap;

use crate::core::simulation::engine::SimulationEngine;
use crate::core::simulation::workload::WorkloadGenerator;
use crate::core::simulation::workload_transition::TransitionWorkloadGenerator;
use crate::domain::composition::{
    CompositionEvidence, CompositionExperimentReport, CompositionPolicy,
    CompositionPolicyRunReport, CompositionStudyMatrix, TenantCompositionReport,
    TenantMechanismAdmission,
};
use crate::domain::predictive::TransitionScenario;
use crate::domain::simulation::{
    ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationReport, SyntheticCostModel,
    SyntheticRequest, WorkloadPattern,
};

use super::composition_policy::{
    adaptive_policy_run, build_segments, fixed_policy_run, static_best_strategy, tenant_mixture,
};

pub(super) const WINDOW_SIZE: usize = 20;
pub(super) const FIXED_STRATEGIES: [ExecutionStrategy; 15] = [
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

pub(super) const IMPLEMENTABLE_CONFIGS: [ExecutionStrategy; 13] = [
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
];

#[derive(Clone)]
pub(super) struct SegmentResult {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) requests: Vec<SyntheticRequest>,
    pub(super) direct_cost: f64,
    pub(super) best_strategy: ExecutionStrategy,
    pub(super) best_cost: f64,
    pub(super) reports: HashMap<ExecutionStrategy, SimulationReport>,
}

impl SimulationEngine {
    pub fn run_composition_study_matrix(
        seed: u64,
        request_count: usize,
        cost_model: &SyntheticCostModel,
    ) -> CompositionStudyMatrix {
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
        CompositionStudyMatrix {
            seed,
            request_count,
            experiments: workloads
                .into_iter()
                .map(|workload| {
                    let tenants = if workload == WorkloadPattern::MultiTenant {
                        5
                    } else {
                        1
                    };
                    let mut requests =
                        WorkloadGenerator::generate(workload, request_count, seed, tenants);
                    requests.sort_by_key(|request| request.arrival_tick);
                    Self::run_composition_experiment(
                        workload,
                        seed,
                        requests,
                        cost_model,
                        ResourceLimits::default(),
                        None,
                    )
                })
                .collect(),
        }
    }

    pub fn run_composition_transition_experiment(
        scenario: &TransitionScenario,
        cost_model: &SyntheticCostModel,
        window_size: usize,
    ) -> CompositionExperimentReport {
        let (requests, transition_tick, transition_index) =
            TransitionWorkloadGenerator::generate(scenario);
        Self::run_composition_experiment_with_window(
            scenario.phase1_workload,
            scenario.seed,
            requests,
            cost_model,
            ResourceLimits::default(),
            Some((scenario.kind, transition_tick, transition_index)),
            window_size.max(1),
        )
    }

    pub fn run_tenant_composition_study(
        seed: u64,
        request_count: usize,
        cost_model: &SyntheticCostModel,
    ) -> TenantCompositionReport {
        let mut requests = tenant_mixture(seed, request_count);
        requests.sort_by_key(|request| request.arrival_tick);
        let global = Self::run_composition_experiment(
            WorkloadPattern::MultiTenant,
            seed,
            requests.clone(),
            cost_model,
            ResourceLimits::default(),
            None,
        );
        let global_run = global
            .policy_runs
            .into_iter()
            .find(|run| run.policy == CompositionPolicy::AdaptiveComposition)
            .expect("global composition policy is present");

        let all_requests = requests.clone();
        let mut tenants: HashMap<String, Vec<SyntheticRequest>> = HashMap::new();
        for request in requests {
            tenants
                .entry(request.tenant_id.clone())
                .or_default()
                .push(request);
        }
        let tenant_count = tenants.len().max(1);
        let mut tenant_workloads: Vec<_> = tenants.into_iter().collect();
        tenant_workloads.sort_by(|left, right| left.0.cmp(&right.0));
        let mut per_tenant_runs = Vec::with_capacity(tenant_count);
        let mut tenant_scoped_total_cost = 0.0;
        let mut tenant_scoped_direct_cost = 0.0;
        let mut tenant_scoped_bookkeeping_cost = 0.0;
        let mut tenant_strategies = HashMap::new();
        let mut shared_mechanism_admissions = Vec::with_capacity(tenant_count);
        for (index, (tenant, mut tenant_requests)) in tenant_workloads.into_iter().enumerate() {
            tenant_requests.sort_by_key(|request| request.arrival_tick);
            let workload = if tenant.contains("repetitive") {
                WorkloadPattern::HighlyRepetitive
            } else {
                WorkloadPattern::HighChurn
            };
            let mut limits = ResourceLimits::default();
            limits.max_memory_bytes = (limits.max_memory_bytes / tenant_count as u64).max(1024);
            limits.max_concurrent_executions =
                (limits.max_concurrent_executions / tenant_count).max(1);
            let workload_profile_strategy = static_best_strategy(workload);
            tenant_strategies.insert(tenant.clone(), workload_profile_strategy);
            let result = Self::run_composition_experiment(
                workload,
                seed.wrapping_add(index as u64),
                tenant_requests.clone(),
                cost_model,
                limits.clone(),
                None,
            );
            let evidence = result
                .policy_runs
                .iter()
                .find(|run| run.policy == CompositionPolicy::Direct)
                .and_then(|run| run.segment_reports.first())
                .map(|direct| {
                    super::composition_policy::observe_window(&tenant_requests, direct, &limits)
                })
                .unwrap_or_else(|| CompositionEvidence {
                    observation_count: tenant_requests.len(),
                    tenant_concentration: 1.0,
                    ..CompositionEvidence::default()
                });
            shared_mechanism_admissions.push(TenantMechanismAdmission {
                tenant_id: tenant.clone(),
                workload_profile: workload,
                request_count: tenant_requests.len(),
                selected_strategy: workload_profile_strategy,
                evidence,
                explanation: "Commission 9 workload-profile mapping is applied per tenant while all selected mechanisms run through one shared simulator and resource manager. This profile baseline is preconfigured and has no runtime decision overhead.".to_string(),
            });
            let run = result
                .policy_runs
                .into_iter()
                .find(|run| run.policy == CompositionPolicy::DirectFirstAdaptive)
                .expect("tenant composition policy is present");
            let mut run = run;
            run.policy = CompositionPolicy::TenantScopedComposition;
            tenant_scoped_total_cost += run.total_cost;
            tenant_scoped_direct_cost += run.direct_cost;
            tenant_scoped_bookkeeping_cost += run.decision_cost;
            per_tenant_runs.push((tenant, run));
        }
        let shared_segments = build_segments(
            &all_requests,
            WorkloadPattern::MultiTenant,
            seed,
            cost_model,
            &ResourceLimits::default(),
            WINDOW_SIZE,
        );
        let mut shared_segment_reports = Vec::with_capacity(shared_segments.len());
        for (index, segment) in shared_segments.iter().enumerate() {
            shared_segment_reports.push(Self::run_shared_tenant_strategy_experiment(
                "Commission 10 shared tenant-admission mechanisms",
                WorkloadPattern::MultiTenant,
                seed.wrapping_add(index as u64),
                segment.requests.clone(),
                cost_model,
                ResourceLimits::default(),
                FaultInjectionConfig::default(),
                Some(segment.direct_cost),
                &tenant_strategies,
            ));
        }
        let shared_direct_cost: f64 = shared_segments
            .iter()
            .map(|segment| segment.direct_cost)
            .sum();
        let shared_total_cost: f64 = shared_segment_reports
            .iter()
            .map(|report| report.economics.total_synthetic_cost)
            .sum();
        let shared_mechanism_run = CompositionPolicyRunReport {
            policy: CompositionPolicy::SharedTenantAdmission,
            selected_static_strategy: None,
            direct_cost: shared_direct_cost,
            total_cost: shared_total_cost,
            net_savings: shared_direct_cost - shared_total_cost,
            decision_cost: 0.0,
            decisions: Vec::new(),
            segment_reports: shared_segment_reports,
            transition_metrics: None,
        };
        TenantCompositionReport {
            seed,
            request_count,
            tenant_count,
            global_total_cost: global_run.total_cost,
            tenant_scoped_total_cost,
            tenant_scoped_bookkeeping_cost,
            tenant_scoped_net_savings: tenant_scoped_direct_cost - tenant_scoped_total_cost,
            shared_mechanism_net_savings: shared_mechanism_run.net_savings,
            shared_mechanism_run,
            shared_mechanism_admissions,
            resource_budget_per_tenant: ResourceLimits::default().max_memory_bytes
                / tenant_count as u64,
            global_run,
            per_tenant_runs,
            cross_tenant_isolation_note: "The shared-admission run uses one mechanism state and resource manager with tenant-key isolation. Per-tenant adaptive runs use separate replays with partitioned memory/concurrency budgets, so cross-tenant contention under partitioned quotas is not simulated.".to_string(),
        }
    }

    pub fn run_composition_experiment(
        workload: WorkloadPattern,
        seed: u64,
        requests: Vec<SyntheticRequest>,
        cost_model: &SyntheticCostModel,
        limits: ResourceLimits,
        transition: Option<(crate::domain::predictive::TransitionKind, u64, usize)>,
    ) -> CompositionExperimentReport {
        Self::run_composition_experiment_with_window(
            workload,
            seed,
            requests,
            cost_model,
            limits,
            transition,
            WINDOW_SIZE,
        )
    }

    pub fn run_mechanism_correctness_suite(
    ) -> crate::domain::composition::MechanismCorrectnessReport {
        super::correctness::run_mechanism_correctness_suite()
    }

    fn run_composition_experiment_with_window(
        workload: WorkloadPattern,
        seed: u64,
        requests: Vec<SyntheticRequest>,
        cost_model: &SyntheticCostModel,
        limits: ResourceLimits,
        transition: Option<(crate::domain::predictive::TransitionKind, u64, usize)>,
        window_size: usize,
    ) -> CompositionExperimentReport {
        let static_best_strategy = static_best_strategy(workload);
        let direct_full = Self::run_experiment_with_requests(
            "Commission 10 direct reference",
            ExecutionStrategy::DirectExecution,
            workload,
            seed,
            requests.clone(),
            cost_model,
            limits.clone(),
            FaultInjectionConfig::default(),
            None,
            None,
        )
        .0;
        let baseline_cost = direct_full.economics.total_synthetic_cost;
        let mut fixed_reports = vec![direct_full];
        for strategy in FIXED_STRATEGIES.iter().copied().skip(1) {
            fixed_reports.push(
                Self::run_experiment_with_requests(
                    "Commission 10 fixed strategy comparison",
                    strategy,
                    workload,
                    seed,
                    requests.clone(),
                    cost_model,
                    limits.clone(),
                    FaultInjectionConfig::default(),
                    Some(baseline_cost),
                    None,
                )
                .0,
            );
        }

        let segments = build_segments(&requests, workload, seed, cost_model, &limits, window_size);
        let policy_runs = vec![
            fixed_policy_run(
                CompositionPolicy::Direct,
                ExecutionStrategy::DirectExecution,
                &segments,
                transition,
                None,
            ),
            fixed_policy_run(
                CompositionPolicy::StaticBestConfiguration,
                static_best_strategy,
                &segments,
                transition,
                Some(static_best_strategy),
            ),
            fixed_policy_run(
                CompositionPolicy::ExistingAdaptive,
                ExecutionStrategy::AdaptiveGalx,
                &segments,
                transition,
                None,
            ),
            adaptive_policy_run(
                CompositionPolicy::AdaptiveComposition,
                &segments,
                cost_model,
                &limits,
                transition,
                false,
            ),
            adaptive_policy_run(
                CompositionPolicy::DirectFirstAdaptive,
                &segments,
                cost_model,
                &limits,
                transition,
                true,
            ),
            fixed_policy_run(
                CompositionPolicy::OracleUpperBound,
                ExecutionStrategy::OracleUpperBound,
                &segments,
                transition,
                None,
            ),
        ];
        CompositionExperimentReport {
            workload,
            transition: transition.map(|info| info.0),
            seed,
            request_count: requests.len(),
            static_best_strategy,
            fixed_reports,
            policy_runs,
        }
    }
}
