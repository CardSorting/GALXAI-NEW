// [LAYER: CORE]
//! Deterministic FCFS resource-stage scheduler with deadline and priority ordering.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

#[derive(Debug, Clone)]
pub(super) struct StageTask {
    pub id: String,
    pub tenant_id: String,
    pub arrival_ms: u64,
    pub deadline_ms: u64,
    pub service_ms: u64,
    pub priority: u8,
}

#[derive(Debug, Clone, Default)]
pub(super) struct StageOutcome {
    pub success: bool,
    pub finish_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub(super) struct StageSummary {
    pub outcomes: HashMap<String, StageOutcome>,
    pub queue_wait_total_ms: u64,
    pub service_total_ms: u64,
    pub peak_queue_depth: usize,
    pub completed: u64,
    pub failed: u64,
}

pub(super) fn schedule_resource_stage(
    mut tasks: Vec<StageTask>,
    servers: usize,
    rate_per_second: f64,
    burst_capacity: usize,
) -> StageSummary {
    tasks.sort_by(|left, right| {
        left.arrival_ms
            .cmp(&right.arrival_ms)
            .then_with(|| right.priority.cmp(&left.priority))
            .then_with(|| left.tenant_id.cmp(&right.tenant_id))
            .then_with(|| left.id.cmp(&right.id))
    });
    let mut summary = StageSummary::default();
    let mut server_finishes: BinaryHeap<Reverse<u64>> = BinaryHeap::new();
    let mut next_rate_slot = 0u64;
    let mut burst_remaining = burst_capacity;
    for (index, task) in tasks.iter().enumerate() {
        let mut start = task.arrival_ms;
        loop {
            while server_finishes
                .peek()
                .is_some_and(|Reverse(finish)| *finish <= start)
            {
                server_finishes.pop();
            }
            if server_finishes.len() < servers.max(1) {
                break;
            }
            if let Some(Reverse(available)) = server_finishes.pop() {
                start = start.max(available);
            }
        }
        if burst_remaining > 0 {
            burst_remaining -= 1;
        } else if rate_per_second.is_finite() && rate_per_second > 0.0 {
            start = start.max(next_rate_slot);
            next_rate_slot = start.saturating_add((1_000.0 / rate_per_second).ceil() as u64);
        }
        let wait = start.saturating_sub(task.arrival_ms);
        let accepted = start.saturating_add(task.service_ms) <= task.deadline_ms;
        if accepted {
            let finish = start.saturating_add(task.service_ms);
            server_finishes.push(Reverse(finish));
            summary.completed += 1;
            summary.service_total_ms = summary.service_total_ms.saturating_add(task.service_ms);
            summary.queue_wait_total_ms = summary.queue_wait_total_ms.saturating_add(wait);
            summary.outcomes.insert(
                task.id.clone(),
                StageOutcome {
                    success: true,
                    finish_ms: finish,
                },
            );
        } else {
            summary.failed += 1;
            summary.outcomes.insert(
                task.id.clone(),
                StageOutcome {
                    success: false,
                    finish_ms: task.deadline_ms,
                },
            );
        }
        if wait > 0 {
            let arrived = tasks[..=index]
                .iter()
                .filter(|candidate| candidate.arrival_ms <= start)
                .count();
            summary.peak_queue_depth = summary
                .peak_queue_depth
                .max(arrived.saturating_sub(servers));
        }
    }
    summary
}
