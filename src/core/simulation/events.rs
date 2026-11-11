// [LAYER: CORE]
//! Discrete-event queue ordering and execution dispatch.

use std::collections::{BinaryHeap, HashMap, VecDeque};

use crate::core::simulation::buffering_sim::BroccoliBufferingSimulator;
use crate::core::simulation::resources::sync_memory_footprint;
use crate::core::simulation::resources::VirtualResourceManager;
use crate::core::simulation::single_flight_sim::SingleFlightSimulator;
use crate::domain::causal_trace::{CausalOperation, CausalTraceRecord, OperationTreatment};
use crate::domain::simulation::{ExecutionAccounting, OperationAccounting, SyntheticRequest};

pub(super) fn add_single_flight_wait_ticks(
    operations: &mut OperationAccounting,
    request: &SyntheticRequest,
    current_tick: u64,
) {
    operations.single_flight_wait_ticks = operations
        .single_flight_wait_ticks
        .saturating_add(current_tick.saturating_sub(request.arrival_tick));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn wake_expired_flight_waiters(
    current_tick: u64,
    flights: &mut SingleFlightSimulator,
    waiters_by_leader: &mut HashMap<String, Vec<usize>>,
    requests: &[SyntheticRequest],
    ops: &mut OperationAccounting,
    execs: &mut ExecutionAccounting,
    pending: &mut VecDeque<(String, usize, bool)>,
    causal_trace: &mut Vec<CausalTraceRecord>,
) {
    for (leader_id, _) in flights.check_timeouts(current_tick) {
        if let Some(waiters) = waiters_by_leader.remove(&leader_id) {
            for req_idx in waiters {
                let request = &requests[req_idx];
                causal_trace.push(CausalTraceRecord {
                    request_id: request.request_id.clone(),
                    tenant_id: request.tenant_id.clone(),
                    execution_identity: request.execution_identity.clone(),
                    tick: current_tick,
                    operation: CausalOperation::SingleFlightTimeout,
                    treatment: OperationTreatment::Added,
                    quantity: 1,
                    causal_group: Some(format!("singleflight:{leader_id}")),
                    explanation: "The leader flight expired before completion; the waiter bypasses coordination and is dispatched independently.".into(),
                });
                ops.single_flight_bypasses += 1;
                add_single_flight_wait_ticks(ops, &requests[req_idx], current_tick);
                execs.bypassed_requests += 1;
                pending.push_back((String::new(), req_idx, false));
            }
        }
    }
}

pub(super) fn read_database_state(
    buffering: &mut BroccoliBufferingSimulator,
    use_read_through: bool,
    request: &SyntheticRequest,
    resources: &mut VirtualResourceManager,
    accounted_bytes: &mut u64,
) -> String {
    let result = if use_read_through {
        resources.record_cpu_units(1);
        buffering.read(&request.tenant_id, &request.execution_identity)
    } else {
        buffering.read_direct(&request.tenant_id, &request.execution_identity)
    };
    sync_memory_footprint(
        resources,
        accounted_bytes,
        buffering.current_memory_bytes() as u64,
    );
    result
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) enum SimEventKind {
    RequestArrival {
        req_idx: usize,
    },
    ExecutionComplete {
        flight_id: String,
        req_idx: usize,
        is_leader: bool,
    },
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) struct SimEvent {
    pub(super) tick: u64,
    pub(super) seq: u64,
    pub(super) kind: SimEventKind,
}

impl Ord for SimEvent {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other
            .tick
            .cmp(&self.tick)
            .then_with(|| other.seq.cmp(&self.seq))
    }
}

impl PartialOrd for SimEvent {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

pub(super) fn dispatch_pending(
    pending: &mut VecDeque<(String, usize, bool)>,
    requests: &[SyntheticRequest],
    resource_mgr: &mut VirtualResourceManager,
    event_queue: &mut BinaryHeap<SimEvent>,
    event_seq: &mut u64,
    current_tick: u64,
) {
    while !pending.is_empty() {
        if resource_mgr.acquire_slot() {
            let (flight_id, req_idx, is_leader) = pending.pop_front().unwrap();
            let req = &requests[req_idx];
            let token_ticks = (req.expected_tokens as u64) / 10;
            let payload_ticks = (req.payload_bytes as u64) / 2048;
            let simulated_exec_latency = (30 + token_ticks + payload_ticks).max(10);
            *event_seq += 1;
            event_queue.push(SimEvent {
                tick: current_tick + simulated_exec_latency,
                seq: *event_seq,
                kind: SimEventKind::ExecutionComplete {
                    flight_id,
                    req_idx,
                    is_leader,
                },
            });
        } else {
            break;
        }
    }
}
