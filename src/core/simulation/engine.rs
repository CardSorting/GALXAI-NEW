// [LAYER: CORE]
// @sovereign-ignore SPI-203
//! Deterministic Simulation Engine & Strategy Comparative Harness.
//!
//! Runs discrete-event mechanism ablations and policy comparisons with attributable costs.

use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

use crate::core::simulation::events::{
    add_single_flight_wait_ticks, dispatch_pending, read_database_state,
    wake_expired_flight_waiters, SimEvent, SimEventKind,
};
use crate::core::simulation::reporting::finalize_simulation;

use crate::core::simulation::adaptive::AdaptiveDecisionEngine;
use crate::core::simulation::buffering_sim::BroccoliBufferingSimulator;
use crate::core::simulation::cas_sim::CasSimulator;
use crate::core::simulation::classifier::WorkloadClassifier;
use crate::core::simulation::economic_predictor::EconomicPredictor;
use crate::core::simulation::faults::FaultInjector;
use crate::core::simulation::hysteresis::HysteresisController;
use crate::core::simulation::joyride_sim::JoyRideSimulator;
use crate::core::simulation::mechanism_admission::{
    joyride_enabled as decide_joyride, JoyRideDecisionUse,
};
use crate::core::simulation::oracle::OracleSimulator;
use crate::core::simulation::policy_trace::{
    record_heuristic_decision, record_hysteresis_outcome, track_prediction,
};
use crate::core::simulation::resources::{sync_memory_footprint, VirtualResourceManager};
use crate::core::simulation::single_flight_sim::{SingleFlightEntryResult, SingleFlightSimulator};
use crate::domain::causal_trace::{CausalOperation, CausalTraceRecord, OperationTreatment};
use crate::domain::predictive::{
    HysteresisConfig, MechanismPrediction, OptimizationAdmissionDecision, OptimizationMechanism,
    ProbabilisticClassification, TransitionKind, TransitionMetrics,
};
use crate::domain::simulation::{
    ExecutionAccounting, ExecutionStrategy, FaultInjectionConfig, OperationAccounting,
    ResourceLimits, SimulationReport, SyntheticCostModel, WorkloadPattern,
};

pub struct SimulationEngine;

#[allow(clippy::too_many_arguments)]
fn push_causal(
    trace: &mut Vec<CausalTraceRecord>,
    request: &crate::domain::simulation::SyntheticRequest,
    tick: u64,
    operation: CausalOperation,
    treatment: OperationTreatment,
    quantity: u64,
    causal_group: Option<String>,
    explanation: &str,
) {
    trace.push(CausalTraceRecord {
        request_id: request.request_id.clone(),
        tenant_id: request.tenant_id.clone(),
        execution_identity: request.execution_identity.clone(),
        tick,
        operation,
        treatment,
        quantity,
        causal_group,
        explanation: explanation.to_string(),
    });
}

impl SimulationEngine {
    /// Run with explicit predictive observation and stability parameters.
    #[allow(clippy::too_many_arguments)]
    pub fn run_experiment_with_requests_config(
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
        hysteresis_config: HysteresisConfig,
    ) -> (SimulationReport, Option<TransitionMetrics>) {
        Self::run_experiment_with_tenant_overrides_config(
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
            hysteresis_config,
            None,
        )
    }

    /// Run one shared simulation whose mechanisms are admitted per tenant.
    #[allow(clippy::too_many_arguments)]
    pub fn run_shared_tenant_strategy_experiment(
        scenario_name: &str,
        workload: WorkloadPattern,
        seed: u64,
        requests: Vec<crate::domain::simulation::SyntheticRequest>,
        cost_model: &SyntheticCostModel,
        resource_limits: ResourceLimits,
        fault_config: FaultInjectionConfig,
        baseline_cost: Option<f64>,
        tenant_strategies: &HashMap<String, ExecutionStrategy>,
    ) -> SimulationReport {
        Self::run_experiment_with_tenant_overrides_config(
            scenario_name,
            ExecutionStrategy::TenantScopedComposition,
            workload,
            seed,
            requests,
            cost_model,
            resource_limits,
            fault_config,
            baseline_cost,
            None,
            HysteresisConfig::default(),
            Some(tenant_strategies),
        )
        .0
    }

    #[allow(clippy::too_many_arguments)]
    fn run_experiment_with_tenant_overrides_config(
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
        hysteresis_config: HysteresisConfig,
        tenant_strategies: Option<&HashMap<String, ExecutionStrategy>>,
    ) -> (SimulationReport, Option<TransitionMetrics>) {
        let mut resource_mgr = VirtualResourceManager::new(resource_limits.clone());
        let mut fault_injector = FaultInjector::new(fault_config, seed);

        let cache_capacity = resource_limits.max_memory_bytes.max(1024) as usize;
        let mut joyride = JoyRideSimulator::new(cache_capacity, 500); // 500 ticks TTL
        let mut single_flight = SingleFlightSimulator::new(100); // 100 ticks timeout
        let buffering_strategy = tenant_strategies
            .filter(|strategies| {
                strategies
                    .values()
                    .any(|value| value.fixed_write_buffering())
            })
            .map(|_| ExecutionStrategy::FullGalx)
            .unwrap_or(strategy);
        let buffering_mode =
            crate::core::simulation::buffering_sim::BufferingMode::for_strategy(buffering_strategy);
        let buffering_capacity = resource_limits.buffering_memory_capacity();
        let mut buffering = BroccoliBufferingSimulator::new(buffering_mode, buffering_capacity);
        let mut accounted_buffer_bytes = 0u64;
        let mut accounted_joyride_bytes = 0u64;
        let mut cas = CasSimulator::new();

        let oracle_analysis = if strategy == ExecutionStrategy::OracleUpperBound {
            Some(OracleSimulator::pre_analyze(&requests, 500))
        } else {
            None
        };

        let mut classifier = WorkloadClassifier::new(hysteresis_config.observation_window_size);
        let mut hysteresis = HysteresisController::new(hysteresis_config);
        let mut workload_classification: Option<ProbabilisticClassification> = None;
        let mut decision_trace: Vec<MechanismPrediction> = Vec::new();
        let mut causal_trace: Vec<CausalTraceRecord> = Vec::with_capacity(requests.len() * 5);
        let mut buffering_admissions: HashMap<usize, bool> = HashMap::new();
        let mut pending_buffered_requests: HashMap<(String, String), usize> = HashMap::new();
        if let Some((kind, start_tick, start_req)) = transition_info {
            hysteresis.mark_transition_start(kind, start_tick, start_req);
        }

        let mut ops = OperationAccounting::default();
        let mut execs = ExecutionAccounting {
            total_requests: requests.len(),
            ..Default::default()
        };

        let mut current_tick = 0u64;
        let mut latencies: Vec<u64> = Vec::with_capacity(requests.len());
        let mut event_seq = 0u64;
        let mut event_queue: BinaryHeap<SimEvent> = BinaryHeap::new();

        for (i, req) in requests.iter().enumerate() {
            event_seq += 1;
            event_queue.push(SimEvent {
                tick: req.arrival_tick,
                seq: event_seq,
                kind: SimEventKind::RequestArrival { req_idx: i },
            });
        }

        let mut waiters_by_leader: HashMap<String, Vec<usize>> = HashMap::new();
        let mut pending_executions: VecDeque<(String, usize, bool)> = VecDeque::new();
        let mut unique_identities: HashSet<(&str, &str)> = HashSet::new();

        while let Some(event) = event_queue.pop() {
            if event.tick > current_tick {
                let elapsed = event.tick - current_tick;
                resource_mgr.advance_time(elapsed);
                let flushes_before_time_advance = buffering.flushes_performed;
                buffering.advance_time(event.tick);
                if buffering.flushes_performed > flushes_before_time_advance {
                    for (_, flushed_idx) in pending_buffered_requests.drain() {
                        let flushed = &requests[flushed_idx];
                        push_causal(&mut causal_trace, flushed, event.tick, CausalOperation::WriteFlush, OperationTreatment::Consolidated, 1, None, "This request's latest buffered value was persisted as part of a shared database batch.");
                    }
                }
                sync_memory_footprint(
                    &mut resource_mgr,
                    &mut accounted_buffer_bytes,
                    buffering.current_memory_bytes() as u64,
                );
                current_tick = event.tick;

                wake_expired_flight_waiters(
                    current_tick,
                    &mut single_flight,
                    &mut waiters_by_leader,
                    &requests,
                    &mut ops,
                    &mut execs,
                    &mut pending_executions,
                    &mut causal_trace,
                );
            }

            match event.kind {
                SimEventKind::RequestArrival { req_idx } => {
                    include!("engine_request_arrival.rs");
                }

                SimEventKind::ExecutionComplete {
                    flight_id,
                    req_idx,
                    is_leader,
                } => {
                    include!("engine_execution_complete.rs");
                }
            }
        }

        // finalize_simulation performs the end-of-run durability flush. Attribute that batch now.
        for (_, flushed_idx) in pending_buffered_requests.drain() {
            let flushed = &requests[flushed_idx];
            push_causal(
                &mut causal_trace,
                flushed,
                current_tick,
                CausalOperation::WriteFlush,
                OperationTreatment::Consolidated,
                1,
                None,
                "Final simulation flush persisted this request's latest buffered value.",
            );
        }

        finalize_simulation(
            scenario_name,
            strategy,
            workload,
            seed,
            &requests,
            &unique_identities,
            &mut pending_executions,
            &mut waiters_by_leader,
            ops,
            execs,
            latencies,
            current_tick,
            &mut resource_mgr,
            &mut buffering,
            &mut accounted_buffer_bytes,
            &cas,
            &joyride,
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
}
