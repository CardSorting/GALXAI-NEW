// [LAYER: CORE]
//! Simulation finalization, invariant checks, and structured report assembly.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::core::simulation::buffering_sim::BroccoliBufferingSimulator;
use crate::core::simulation::cas_sim::CasSimulator;
use crate::core::simulation::classifier::WorkloadClassifier;
use crate::core::simulation::cost_model::CostModelEvaluator;
use crate::core::simulation::hysteresis::HysteresisController;
use crate::core::simulation::joyride_sim::JoyRideSimulator;
use crate::core::simulation::resources::sync_memory_footprint;
use crate::core::simulation::resources::VirtualResourceManager;
use crate::domain::predictive::{
    MechanismPrediction, ProbabilisticClassification, TransitionKind, TransitionMetrics,
};
use crate::domain::simulation::SyntheticRequest;
use crate::domain::simulation::{
    ExecutionAccounting, ExecutionStrategy, OperationAccounting, PerformanceAccounting,
    SimulationReport, SyntheticCostModel, WorkloadPattern,
};

pub(super) fn drain_unfinished(
    pending_executions: &mut VecDeque<(String, usize, bool)>,
    waiters_by_leader: &mut HashMap<String, Vec<usize>>,
    requests: &[SyntheticRequest],
    executions: &mut ExecutionAccounting,
    resource_mgr: &mut VirtualResourceManager,
    latencies: &mut Vec<u64>,
    current_tick: u64,
) {
    while let Some((_, req_idx, _)) = pending_executions.pop_front() {
        let req = &requests[req_idx];
        executions.failed_requests += 1;
        resource_mgr.dequeue();
        latencies.push(current_tick.saturating_sub(req.arrival_tick).max(100));
    }

    for (_, waiters) in waiters_by_leader.drain() {
        for req_idx in waiters {
            let req = &requests[req_idx];
            executions.failed_requests += 1;
            resource_mgr.dequeue();
            latencies.push(current_tick.saturating_sub(req.arrival_tick).max(100));
        }
    }
}

pub(super) fn synchronize_operations(
    strategy: ExecutionStrategy,
    request_count: usize,
    unique_identities: &HashSet<(&str, &str)>,
    ops: &mut OperationAccounting,
    buffering: &BroccoliBufferingSimulator,
    cas: &CasSimulator,
    joyride: &JoyRideSimulator,
) {
    ops.database_reads = buffering.database_reads;
    // Rows persisted and commit operations are separate: batches reduce commits,
    // while coalescing reduces the number of logical rows that must be written.
    ops.database_writes = buffering
        .total_operations_deferred
        .saturating_add(buffering.immediate_writes);
    ops.database_commit_operations = buffering.flushes_performed + buffering.immediate_writes;
    ops.database_commits_avoided = ops
        .database_writes
        .saturating_sub(ops.database_commit_operations);
    ops.coalesced_writes = buffering.writes_coalesced;
    ops.coalesced_reads = buffering.duplicate_reads_eliminated;
    ops.operations_deferred = buffering.total_operations_deferred;
    ops.queue_operations = ops
        .queue_operations
        .saturating_add(buffering.flushes_performed);
    ops.buffer_flushes = buffering.flushes_performed;
    ops.max_durability_exposure_ticks = buffering.max_durability_exposure_ticks;

    ops.object_storage_writes = cas.storage_writes;
    ops.cas_deduplicated_blobs = cas.duplicate_blobs_detected;
    ops.cas_bytes_avoided = cas.bytes_avoided;
    ops.bytes_hashed = cas.bytes_hashed;
    ops.cas_reference_updates = cas.reference_updates;
    ops.cas_gc_blobs_collected = cas.gc_blobs_collected;

    ops.cache_evictions = joyride.evictions;
    ops.cache_invalidations = joyride.invalidations;
    ops.cache_validations = joyride.validations;
    ops.cache_misses = joyride.lookups.saturating_sub(joyride.valid_reuses);
    ops.additional_operations_introduced = ops.cache_lookups
        + ops.cache_admissions
        + ops.hashing_operations
        + ops.serialization_operations
        + ops.single_flight_joins;
    ops.optimization_overhead =
        ops.cache_validations + ops.queue_operations + buffering.flushes_performed;
    ops.duplicate_operations = match strategy {
        ExecutionStrategy::DirectExecution => {
            request_count.saturating_sub(unique_identities.len()) as u64
        }
        _ => ops.single_flight_bypasses,
    };
}

#[allow(clippy::too_many_arguments)]
pub(super) fn finalize_simulation(
    scenario_name: &str,
    strategy: ExecutionStrategy,
    workload: WorkloadPattern,
    seed: u64,
    requests: &[SyntheticRequest],
    unique_identities: &HashSet<(&str, &str)>,
    pending_executions: &mut VecDeque<(String, usize, bool)>,
    waiters_by_leader: &mut HashMap<String, Vec<usize>>,
    mut ops: OperationAccounting,
    mut execs: ExecutionAccounting,
    mut latencies: Vec<u64>,
    current_tick: u64,
    resource_mgr: &mut VirtualResourceManager,
    buffering: &mut BroccoliBufferingSimulator,
    accounted_buffer_bytes: &mut u64,
    cas: &CasSimulator,
    joyride: &JoyRideSimulator,
    cost_model: &SyntheticCostModel,
    baseline_cost: Option<f64>,
    classifier: WorkloadClassifier,
    hysteresis: HysteresisController,
    transition_info: Option<(TransitionKind, u64, usize)>,
    workload_classification: Option<ProbabilisticClassification>,
    decision_trace: Vec<MechanismPrediction>,
    causal_trace: Vec<crate::domain::causal_trace::CausalTraceRecord>,
) -> (SimulationReport, Option<TransitionMetrics>) {
    drain_unfinished(
        pending_executions,
        waiters_by_leader,
        requests,
        &mut execs,
        resource_mgr,
        &mut latencies,
        current_tick,
    );
    buffering.flush(current_tick);
    sync_memory_footprint(
        resource_mgr,
        accounted_buffer_bytes,
        buffering.current_memory_bytes() as u64,
    );
    synchronize_operations(
        strategy,
        requests.len(),
        unique_identities,
        &mut ops,
        buffering,
        cas,
        joyride,
    );
    let mut causal_trace = causal_trace;
    causal_trace.sort_by(|left, right| {
        left.tick
            .cmp(&right.tick)
            .then_with(|| left.request_id.cmp(&right.request_id))
            .then_with(|| left.operation.cmp(&right.operation))
            .then_with(|| left.explanation.cmp(&right.explanation))
    });
    build_report(
        scenario_name,
        strategy,
        workload,
        seed,
        requests.len(),
        ops,
        execs,
        &mut latencies,
        current_tick,
        resource_mgr,
        cost_model,
        baseline_cost,
        classifier,
        hysteresis,
        transition_info,
        workload_classification,
        decision_trace,
        causal_trace,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_report(
    scenario_name: &str,
    strategy: ExecutionStrategy,
    workload: WorkloadPattern,
    seed: u64,
    request_count: usize,
    mut ops: OperationAccounting,
    executions: ExecutionAccounting,
    latencies: &mut Vec<u64>,
    current_tick: u64,
    resource_mgr: &mut VirtualResourceManager,
    cost_model: &SyntheticCostModel,
    baseline_cost: Option<f64>,
    mut classifier: WorkloadClassifier,
    hysteresis: HysteresisController,
    transition_info: Option<(TransitionKind, u64, usize)>,
    workload_classification: Option<ProbabilisticClassification>,
    decision_trace: Vec<MechanismPrediction>,
    causal_trace: Vec<crate::domain::causal_trace::CausalTraceRecord>,
) -> (SimulationReport, Option<TransitionMetrics>) {
    classifier.overhead.policy_state_transitions = hysteresis.policy_state_transitions;
    classifier.finish(current_tick);
    if matches!(
        strategy,
        ExecutionStrategy::AdaptiveGalx
            | ExecutionStrategy::PredictiveEconomic
            | ExecutionStrategy::PredictiveHysteresis
    ) {
        ops.decision_operations = classifier.overhead.total_decision_operations();
        resource_mgr.record_cpu_units(classifier.overhead.total_cpu_units());
    }

    let mut resources = resource_mgr.snapshot();
    if matches!(
        strategy,
        ExecutionStrategy::AdaptiveGalx
            | ExecutionStrategy::PredictiveEconomic
            | ExecutionStrategy::PredictiveHysteresis
    ) {
        resources.decision_cpu_units = classifier.overhead.total_cpu_units();
    }

    latencies.sort_unstable();
    let p50 = latencies
        .get(latencies.len() * 50 / 100)
        .copied()
        .unwrap_or(0);
    let p95 = latencies
        .get(latencies.len() * 95 / 100)
        .copied()
        .unwrap_or(0);
    let p99 = latencies
        .get(latencies.len() * 99 / 100)
        .copied()
        .unwrap_or(0);
    let mean = if latencies.is_empty() {
        0.0
    } else {
        latencies.iter().sum::<u64>() as f64 / latencies.len() as f64
    };
    let throughput = if current_tick > 0 {
        (request_count as f64 / current_tick as f64) * 100.0
    } else {
        0.0
    };
    let performance = PerformanceAccounting {
        p50_latency_ticks: p50,
        p95_latency_ticks: p95,
        p99_latency_ticks: p99,
        mean_latency_ticks: mean,
        throughput_per_100_ticks: throughput,
        queueing_delay_p95_ticks: p95.saturating_sub(p50),
        total_simulated_ticks: current_tick,
        resource_contention_events: resources.backpressure_events
            + resources.queue_saturation_events
            + resources.cpu_saturation_events,
    };

    let calculated_baseline = baseline_cost
        .unwrap_or_else(|| CostModelEvaluator::calculate_total_cost(cost_model, &ops, &resources));
    let economics = CostModelEvaluator::evaluate_economics(
        cost_model,
        calculated_baseline,
        &ops,
        &resources,
        &classifier.overhead,
    );
    let cost_breakdown =
        CostModelEvaluator::cost_breakdown(cost_model, &ops, &resources, &classifier.overhead);
    CostModelEvaluator::assert_accounting_invariants(&ops)
        .expect("Accounting invariants must hold");

    let report = SimulationReport {
        scenario_name: scenario_name.to_string(),
        strategy,
        workload,
        seed,
        request_count,
        operations: ops,
        resources,
        executions,
        performance,
        economics,
        cost_breakdown,
        decision_overhead: classifier.overhead,
        workload_classification,
        decision_trace,
        causal_trace,
    };
    let transition = transition_info.map(|_| hysteresis.transition_metrics);
    (report, transition)
}
