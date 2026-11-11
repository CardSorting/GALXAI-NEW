// [LAYER: CORE]
//! Window evidence, composition scoring, attribution, and transition metrics.

use std::collections::HashMap;

use crate::core::simulation::engine::SimulationEngine;
use crate::core::simulation::workload::WorkloadGenerator;
use crate::domain::composition::{
    CompositionDecisionRecord, CompositionEvidence, CompositionPolicy, CompositionPolicyRunReport,
    CompositionTransitionMetrics,
};
use crate::domain::predictive::{DecisionOverheadAccounting, OptimizationMechanism};
use crate::domain::simulation::{
    ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationReport, SyntheticCostModel,
    SyntheticRequest, WorkloadPattern,
};

use super::composition_study::{SegmentResult, FIXED_STRATEGIES, IMPLEMENTABLE_CONFIGS};

pub(super) fn build_segments(
    requests: &[SyntheticRequest],
    workload: WorkloadPattern,
    seed: u64,
    cost_model: &SyntheticCostModel,
    limits: &ResourceLimits,
    window_size: usize,
) -> Vec<SegmentResult> {
    requests
        .chunks(window_size.max(1))
        .enumerate()
        .map(|(segment_index, chunk)| {
            let start = segment_index * window_size.max(1);
            let end = start + chunk.len();
            let mut segment_requests = chunk.to_vec();
            let first_tick = segment_requests
                .first()
                .map(|request| request.arrival_tick)
                .unwrap_or(0);
            for request in &mut segment_requests {
                request.arrival_tick = request.arrival_tick.saturating_sub(first_tick);
            }
            let segment_seed = seed.wrapping_add(segment_index as u64);
            let direct = SimulationEngine::run_experiment_with_requests(
                "Composition segment / Direct",
                ExecutionStrategy::DirectExecution,
                workload,
                segment_seed,
                segment_requests.clone(),
                cost_model,
                limits.clone(),
                FaultInjectionConfig::default(),
                None,
                None,
            )
            .0;
            let direct_cost = direct.economics.total_synthetic_cost;
            let mut reports = HashMap::new();
            reports.insert(ExecutionStrategy::DirectExecution, direct);
            for strategy in FIXED_STRATEGIES.iter().copied().skip(1) {
                let report = SimulationEngine::run_experiment_with_requests(
                    "Composition segment / candidate",
                    strategy,
                    workload,
                    segment_seed,
                    segment_requests.clone(),
                    cost_model,
                    limits.clone(),
                    FaultInjectionConfig::default(),
                    Some(direct_cost),
                    None,
                )
                .0;
                reports.insert(strategy, report);
            }
            let (best_strategy, best_cost) = IMPLEMENTABLE_CONFIGS
                .iter()
                .filter_map(|strategy| {
                    reports
                        .get(strategy)
                        .map(|report| (*strategy, report.economics.total_synthetic_cost))
                })
                .min_by(|left, right| left.1.total_cmp(&right.1))
                .unwrap_or((ExecutionStrategy::DirectExecution, direct_cost));
            SegmentResult {
                start,
                end,
                requests: segment_requests,
                direct_cost,
                best_strategy,
                best_cost,
                reports,
            }
        })
        .collect()
}

pub(super) fn fixed_policy_run(
    policy: CompositionPolicy,
    strategy: ExecutionStrategy,
    segments: &[SegmentResult],
    transition: Option<(crate::domain::predictive::TransitionKind, u64, usize)>,
    selected_static_strategy: Option<ExecutionStrategy>,
) -> CompositionPolicyRunReport {
    let segment_reports: Vec<_> = segments
        .iter()
        .filter_map(|segment| segment.reports.get(&strategy).cloned())
        .collect();
    let direct_cost: f64 = segments.iter().map(|segment| segment.direct_cost).sum();
    let total_cost: f64 = segment_reports
        .iter()
        .map(|report| report.economics.total_synthetic_cost)
        .sum();
    let decisions = if let Some(selected_strategy) = selected_static_strategy {
        vec![CompositionDecisionRecord {
            decision_index: 0,
            request_start_index: 0,
            request_end_index: segments.last().map(|segment| segment.end).unwrap_or(0),
            selected_strategy,
            selected_mechanisms: mechanisms_for(selected_strategy),
            evidence: CompositionEvidence::default(),
            expected_net_benefit: direct_cost - total_cost,
            actual_net_benefit: direct_cost - total_cost,
            decision_cost: 0.0,
            explanation:
                "Fixed configuration selected from Commission 9 workload results before execution."
                    .to_string(),
        }]
    } else {
        Vec::new()
    };
    let transition_metrics = transition.map(|(_, _, transition_index)| {
        fixed_transition_metrics(strategy, segments, transition_index, direct_cost)
    });
    CompositionPolicyRunReport {
        policy,
        selected_static_strategy,
        direct_cost,
        total_cost,
        net_savings: direct_cost - total_cost,
        decision_cost: 0.0,
        decisions,
        segment_reports,
        transition_metrics,
    }
}

pub(super) fn adaptive_policy_run(
    policy: CompositionPolicy,
    segments: &[SegmentResult],
    cost_model: &SyntheticCostModel,
    limits: &ResourceLimits,
    transition: Option<(crate::domain::predictive::TransitionKind, u64, usize)>,
    direct_first: bool,
) -> CompositionPolicyRunReport {
    let mut decisions = Vec::with_capacity(segments.len());
    let mut segment_reports = Vec::with_capacity(segments.len());
    let mut selected_strategies = Vec::with_capacity(segments.len());
    let mut previous_evidence: Option<CompositionEvidence> = None;
    let mut total_decision_cost = 0.0;
    let mut direct_cost = 0.0;
    let mut total_cost = 0.0;

    for (index, segment) in segments.iter().enumerate() {
        direct_cost += segment.direct_cost;
        let evidence = previous_evidence.clone().unwrap_or_default();
        let (strategy, explanation, expected_benefit) = if index == 0 {
            if direct_first {
                (
                    ExecutionStrategy::DirectExecution,
                    "Cold start: execute directly while collecting the first evidence window."
                        .to_string(),
                    0.0,
                )
            } else {
                (
                    ExecutionStrategy::JoyRideSingleFlightOnly,
                    "Bounded JoyRide + Single-flight probe; no future workload knowledge is used."
                        .to_string(),
                    0.0,
                )
            }
        } else {
            let selected = select_composition(&evidence, cost_model);
            let score = expected_score(selected, &evidence, cost_model);
            (
                selected,
                format!(
                    "Selected from the preceding {}-request observation window; estimated net value {:.3} units.",
                    evidence.observation_count, score
                ),
                score,
            )
        };
        let mut report = segment.reports.get(&strategy).cloned().unwrap_or_else(|| {
            segment
                .reports
                .get(&ExecutionStrategy::DirectExecution)
                .expect("direct candidate is available")
                .clone()
        });
        let changed = selected_strategies
            .last()
            .is_some_and(|previous| *previous != strategy);
        let decision_cost = if index == 0 && direct_first {
            0.0
        } else {
            charge_composition_decision(&mut report, cost_model, &evidence, changed)
        };
        total_decision_cost += decision_cost;
        total_cost += report.economics.total_synthetic_cost;
        let actual_benefit = segment.direct_cost - report.economics.total_synthetic_cost;
        decisions.push(CompositionDecisionRecord {
            decision_index: index,
            request_start_index: segment.start,
            request_end_index: segment.end,
            selected_strategy: strategy,
            selected_mechanisms: mechanisms_for(strategy),
            evidence,
            expected_net_benefit: expected_benefit,
            actual_net_benefit: actual_benefit,
            decision_cost,
            explanation,
        });
        selected_strategies.push(strategy);
        segment_reports.push(report);
        previous_evidence = Some(observe_window(
            &segment.requests,
            segment_reports.last().expect("segment report was added"),
            limits,
        ));
    }

    let transition_metrics = transition.map(|(_, _, transition_index)| {
        adaptive_transition_metrics(segments, &decisions, &selected_strategies, transition_index)
    });
    CompositionPolicyRunReport {
        policy,
        selected_static_strategy: None,
        direct_cost,
        total_cost,
        net_savings: direct_cost - total_cost,
        decision_cost: total_decision_cost,
        decisions,
        segment_reports,
        transition_metrics,
    }
}

pub(super) fn observe_window(
    requests: &[SyntheticRequest],
    previous_report: &SimulationReport,
    limits: &ResourceLimits,
) -> CompositionEvidence {
    let mut key_counts: HashMap<(&str, &str), usize> = HashMap::new();
    let mut payload_counts: HashMap<(&str, &str), usize> = HashMap::new();
    let mut tenant_counts: HashMap<&str, usize> = HashMap::new();
    let mut last_key_tick: HashMap<(&str, &str), u64> = HashMap::new();
    let mut reused = 0usize;
    let mut payload_reused = 0usize;
    let mut concurrent_duplicates = 0usize;
    let mut max_key_count = 0usize;
    for request in requests {
        let key = (
            request.tenant_id.as_str(),
            request.execution_identity.as_str(),
        );
        let count = key_counts.entry(key).or_default();
        max_key_count = max_key_count.max(*count + 1);
        if *count > 0 {
            reused += 1;
        }
        if last_key_tick
            .get(&key)
            .is_some_and(|tick| request.arrival_tick.saturating_sub(*tick) <= 35)
        {
            concurrent_duplicates += 1;
        }
        *count += 1;
        last_key_tick.insert(key, request.arrival_tick);
        let payload = (request.tenant_id.as_str(), request.prompt.as_str());
        let payload_count = payload_counts.entry(payload).or_default();
        if *payload_count > 0 {
            payload_reused += 1;
        }
        *payload_count += 1;
        *tenant_counts.entry(request.tenant_id.as_str()).or_default() += 1;
    }
    let total = requests.len().max(1) as f64;
    let max_tenant = tenant_counts.values().copied().max().unwrap_or(0);
    let mean_payload = requests
        .iter()
        .map(|request| request.payload_bytes as f64)
        .sum::<f64>()
        / total;
    let memory_limit = limits.max_memory_bytes.max(1) as f64;
    CompositionEvidence {
        observation_count: requests.len(),
        key_reuse_rate: reused as f64 / total,
        concurrent_duplicate_rate: concurrent_duplicates as f64 / total,
        payload_reuse_rate: payload_reused as f64 / total,
        hot_key_share: max_key_count as f64 / total,
        tenant_concentration: max_tenant as f64 / total,
        mean_payload_bytes: mean_payload,
        volatility_rate: 1.0 - reused as f64 / total,
        memory_pressure_ratio: previous_report.resources.peak_memory_bytes as f64 / memory_limit,
        queue_depth: previous_report.resources.peak_queue_depth,
    }
}

fn select_composition(
    evidence: &CompositionEvidence,
    model: &SyntheticCostModel,
) -> ExecutionStrategy {
    let mut best = (ExecutionStrategy::DirectExecution, 0.0f64, 0usize);
    for strategy in IMPLEMENTABLE_CONFIGS {
        let mechanisms = mechanisms_for(strategy);
        if evidence.memory_pressure_ratio > 0.85
            && mechanisms.contains(&OptimizationMechanism::WriteBuffering)
        {
            continue;
        }
        if evidence.queue_depth > 500 && mechanisms.contains(&OptimizationMechanism::SingleFlight) {
            continue;
        }
        let score = expected_score(strategy, evidence, model);
        let complexity = mechanisms.len();
        if score > best.1 + 0.001 || ((score - best.1).abs() <= 0.001 && complexity < best.2) {
            best = (strategy, score, complexity);
        }
    }
    if best.1 > 0.0 {
        best.0
    } else {
        ExecutionStrategy::DirectExecution
    }
}

fn expected_score(
    strategy: ExecutionStrategy,
    evidence: &CompositionEvidence,
    model: &SyntheticCostModel,
) -> f64 {
    let scale = SyntheticCostModel::UNIT_SCALE as f64;
    let requests = evidence.observation_count as f64;
    let provider = model.provider_invocation_cost as f64 / scale;
    let database_row = (model.database_write_cost + model.database_commit_cost) as f64 / scale;
    let storage = model.storage_write_cost as f64 / scale;
    let network = model.network_egress_cost_per_kb as f64 / scale;
    let hash = model.hashing_cost_per_kb as f64 / scale;
    let db_deferred = model.buffering_deferred_cost as f64 / scale;
    let cache_overhead = (model.cache_lookup_cost + model.cache_validation_cost) as f64 / scale;
    let coordination = (model.queue_operation_cost * 2) as f64 / scale;
    let joyride = requests
        * (evidence.key_reuse_rate * provider
            - cache_overhead
            - evidence.mean_payload_bytes / 1024.0
                * model.memory_retention_cost_per_kb_tick as f64
                / scale
                * 20.0);
    let single_flight = requests * (evidence.concurrent_duplicate_rate * provider - coordination);
    let buffering = requests
        * (evidence.key_reuse_rate * database_row * 0.5
            - db_deferred
            - evidence.mean_payload_bytes / 1024.0
                * model.memory_retention_cost_per_kb_tick as f64
                / scale
                * 10.0);
    let cas = requests
        * (evidence.payload_reuse_rate
            * (storage + evidence.mean_payload_bytes / 1024.0 * network)
            - evidence.mean_payload_bytes / 1024.0 * hash
            - model.cas_metadata_cost as f64 / scale);
    let includes = mechanisms_for(strategy);
    let mut score = 0.0;
    if includes.contains(&OptimizationMechanism::JoyRide) {
        score += joyride;
    }
    if includes.contains(&OptimizationMechanism::SingleFlight) {
        score += single_flight;
    }
    if includes.contains(&OptimizationMechanism::WriteBuffering) {
        score += buffering;
    }
    if includes.contains(&OptimizationMechanism::CasDeduplication) {
        score += cas;
    }
    if includes.contains(&OptimizationMechanism::JoyRide)
        && includes.contains(&OptimizationMechanism::SingleFlight)
    {
        score -= joyride.abs().min(single_flight.abs()) * evidence.concurrent_duplicate_rate * 0.5;
    }
    score - includes.len() as f64 * 0.05
}

fn mechanisms_for(strategy: ExecutionStrategy) -> Vec<OptimizationMechanism> {
    let mut mechanisms = Vec::with_capacity(4);
    if strategy.fixed_joyride() {
        mechanisms.push(OptimizationMechanism::JoyRide);
    }
    if strategy.fixed_single_flight() {
        mechanisms.push(OptimizationMechanism::SingleFlight);
    }
    if strategy.fixed_write_buffering() {
        mechanisms.push(OptimizationMechanism::WriteBuffering);
    }
    if strategy.fixed_cas() {
        mechanisms.push(OptimizationMechanism::CasDeduplication);
    }
    mechanisms
}

pub(super) fn static_best_strategy(workload: WorkloadPattern) -> ExecutionStrategy {
    match workload {
        WorkloadPattern::UniformRandom => ExecutionStrategy::JoyRideOnly,
        WorkloadPattern::HighlyRepetitive
        | WorkloadPattern::Zipfian
        | WorkloadPattern::ConcurrentHotKeys
        | WorkloadPattern::MultiTenant => ExecutionStrategy::JoyRideSingleFlightBroccoliDb,
        WorkloadPattern::Bursty
        | WorkloadPattern::LargePayload
        | WorkloadPattern::Mixed
        | WorkloadPattern::Adversarial => ExecutionStrategy::FullGalx,
        WorkloadPattern::HighChurn => ExecutionStrategy::DirectExecution,
    }
}

fn charge_composition_decision(
    report: &mut SimulationReport,
    model: &SyntheticCostModel,
    evidence: &CompositionEvidence,
    changed: bool,
) -> f64 {
    let mut overhead = DecisionOverheadAccounting::default();
    overhead.observation_cpu_units = 2;
    overhead.feature_extraction_cpu_units = 4;
    overhead.prediction_cpu_units = 2;
    overhead.policy_evaluations = 1;
    overhead.reclassifications = 1;
    if evidence.observation_count > 0 {
        overhead.memory_tracking_bytes = (evidence.observation_count * 48) as u64;
        overhead.memory_tracking_byte_ticks = overhead.memory_tracking_bytes.saturating_mul(20);
    }
    overhead.policy_state_transitions = u64::from(changed);
    let cost = overhead.calculate_overhead_cost(model);
    report.decision_overhead.observation_cpu_units += overhead.observation_cpu_units;
    report.decision_overhead.feature_extraction_cpu_units += overhead.feature_extraction_cpu_units;
    report.decision_overhead.prediction_cpu_units += overhead.prediction_cpu_units;
    report.decision_overhead.policy_evaluations += overhead.policy_evaluations;
    report.decision_overhead.reclassifications += overhead.reclassifications;
    report.decision_overhead.memory_tracking_bytes += overhead.memory_tracking_bytes;
    report.decision_overhead.memory_tracking_byte_ticks += overhead.memory_tracking_byte_ticks;
    report.decision_overhead.policy_state_transitions += overhead.policy_state_transitions;
    report.resources.synthetic_cpu_units += overhead.total_cpu_units();
    report.resources.decision_cpu_units += overhead.total_cpu_units();
    report.cost_breakdown.decision_overhead += cost;
    report.economics.total_synthetic_cost += cost;
    report.economics.decision_overhead_cost += cost;
    report.economics.net_synthetic_savings -= cost;
    report.economics.savings_ratio_pct = if report.economics.total_synthetic_cost > 0.0 {
        (report.economics.net_synthetic_savings
            / (report.economics.total_synthetic_cost + report.economics.net_synthetic_savings))
            * 100.0
    } else {
        0.0
    };
    report.economics.break_even_achieved = report.economics.net_synthetic_savings > 0.0;
    cost
}

fn fixed_transition_metrics(
    strategy: ExecutionStrategy,
    segments: &[SegmentResult],
    transition_index: usize,
    _direct_cost: f64,
) -> CompositionTransitionMetrics {
    let end_index = segments.last().map(|segment| segment.end).unwrap_or(0);
    let adaptation_at = segments
        .iter()
        .find(|segment| segment.start >= transition_index && segment.best_strategy == strategy)
        .map(|segment| segment.start);
    let mut cost_before = 0.0;
    let mut unnecessary = 0.0;
    let mut missed = 0.0;
    let mut suboptimal_ticks = 0u64;
    let mut measured_post_transition = false;
    for segment in segments {
        let report = segment.reports.get(&strategy);
        if segment.start < transition_index {
            continue;
        }
        measured_post_transition = true;
        let cost = report
            .map(|run| run.economics.total_synthetic_cost)
            .unwrap_or(segment.direct_cost);
        if adaptation_at.is_none_or(|at| segment.start < at) {
            cost_before += cost;
        }
        unnecessary += (cost - segment.direct_cost).max(0.0);
        missed += (cost - segment.best_cost).max(0.0);
        if cost > segment.best_cost {
            suboptimal_ticks += report
                .map(|run| run.performance.total_simulated_ticks)
                .unwrap_or(0);
        }
    }
    let post_transition_requests = end_index.saturating_sub(transition_index);
    let adaptation_delay = adaptation_at
        .map(|at| at.saturating_sub(transition_index))
        .unwrap_or(post_transition_requests);
    CompositionTransitionMetrics {
        detection_delay_requests: post_transition_requests,
        adaptation_delay_requests: adaptation_delay,
        cost_before_adaptation: if measured_post_transition {
            cost_before
        } else {
            0.0
        },
        missed_optimization_cost: missed,
        unnecessary_optimization_cost: unnecessary,
        policy_changes: 0,
        time_in_suboptimal_config_ticks: suboptimal_ticks,
        recovery_time_requests: adaptation_delay,
    }
}

fn adaptive_transition_metrics(
    segments: &[SegmentResult],
    decisions: &[CompositionDecisionRecord],
    selected: &[ExecutionStrategy],
    transition_index: usize,
) -> CompositionTransitionMetrics {
    let detection_at = decisions
        .iter()
        .enumerate()
        .skip(1)
        .find(|(index, decision)| {
            segments[*index].start >= transition_index
                && evidence_distance(&decisions[*index - 1].evidence, &decision.evidence) >= 0.25
        })
        .map(|(_, decision)| decision.request_start_index);
    let adaptation_at = segments
        .iter()
        .zip(selected.iter())
        .find(|(segment, strategy)| {
            segment.start >= transition_index && segment.best_strategy == **strategy
        })
        .map(|(segment, _)| segment.start);
    let mut changes = 0;
    let mut cost_before_adaptation = 0.0;
    let mut missed = 0.0;
    let mut unnecessary = 0.0;
    let mut suboptimal_ticks = 0u64;
    let mut stable_recovery = None;
    for index in 0..segments.len() {
        if index > 0 && selected[index] != selected[index - 1] {
            changes += 1;
        }
        let segment = &segments[index];
        if segment.start < transition_index {
            continue;
        }
        let report = &decisions[index];
        let actual_cost = segment.direct_cost - report.actual_net_benefit;
        unnecessary += (actual_cost - segment.direct_cost).max(0.0);
        missed += (actual_cost - segment.best_cost).max(0.0);
        if actual_cost > segment.best_cost {
            suboptimal_ticks += segment
                .reports
                .get(&selected[index])
                .map(|run| run.performance.total_simulated_ticks)
                .unwrap_or(0);
        }
        if segment.start >= transition_index && adaptation_at.is_none_or(|at| segment.start < at) {
            cost_before_adaptation += actual_cost;
        }
        if segment.start >= transition_index
            && index + 1 < segments.len()
            && selected[index] == segment.best_strategy
            && selected[index + 1] == segments[index + 1].best_strategy
        {
            stable_recovery = Some(segment.end.saturating_sub(transition_index));
        }
    }
    CompositionTransitionMetrics {
        detection_delay_requests: detection_at
            .map(|at| at.saturating_sub(transition_index))
            .unwrap_or_else(|| {
                segments.last().map(|segment| segment.end).unwrap_or(0)
                    - transition_index.min(segments.last().map(|s| s.end).unwrap_or(0))
            }),
        adaptation_delay_requests: adaptation_at
            .map(|at| at.saturating_sub(transition_index))
            .unwrap_or_else(|| {
                segments.last().map(|segment| segment.end).unwrap_or(0)
                    - transition_index.min(segments.last().map(|s| s.end).unwrap_or(0))
            }),
        cost_before_adaptation,
        missed_optimization_cost: missed,
        unnecessary_optimization_cost: unnecessary,
        policy_changes: changes,
        time_in_suboptimal_config_ticks: suboptimal_ticks,
        recovery_time_requests: stable_recovery.unwrap_or_else(|| {
            segments.last().map(|segment| segment.end).unwrap_or(0)
                - transition_index.min(segments.last().map(|s| s.end).unwrap_or(0))
        }),
    }
}

fn evidence_distance(left: &CompositionEvidence, right: &CompositionEvidence) -> f64 {
    (left.key_reuse_rate - right.key_reuse_rate)
        .abs()
        .max((left.concurrent_duplicate_rate - right.concurrent_duplicate_rate).abs())
        .max((left.payload_reuse_rate - right.payload_reuse_rate).abs())
        .max((left.tenant_concentration - right.tenant_concentration).abs())
        .max((left.volatility_rate - right.volatility_rate).abs())
}

pub(super) fn tenant_mixture(seed: u64, request_count: usize) -> Vec<SyntheticRequest> {
    let repetitive_count = request_count.saturating_mul(3) / 4;
    let churn_count = request_count.saturating_sub(repetitive_count);
    let mut repetitive =
        WorkloadGenerator::generate(WorkloadPattern::HighlyRepetitive, repetitive_count, seed, 1);
    let mut churn = WorkloadGenerator::generate(
        WorkloadPattern::HighChurn,
        churn_count,
        seed.wrapping_add(500),
        1,
    );
    for (index, request) in repetitive.iter_mut().enumerate() {
        request.tenant_id = "tenant_repetitive".to_string();
        request.request_id = format!("req_rep_tenant_{index:05}");
    }
    for (index, request) in churn.iter_mut().enumerate() {
        request.tenant_id = "tenant_churn".to_string();
        request.request_id = format!("req_churn_tenant_{index:05}");
    }
    repetitive.extend(churn);
    repetitive.sort_by_key(|request| request.arrival_tick);
    repetitive
}
