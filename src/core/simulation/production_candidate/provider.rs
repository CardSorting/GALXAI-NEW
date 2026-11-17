// [LAYER: CORE]
//! Deterministic discrete-event provider queue, retry, and failure model.

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BinaryHeap};

use crate::domain::commission12::ProviderExecutionProfile;

use super::types::{ProviderAttemptTrace, ProviderExecutionMetrics};

#[derive(Debug, Clone)]
pub struct CandidateProviderRequest {
    pub request_id: String,
    pub tenant_pseudonym: String,
    pub arrival_ms: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

#[derive(Debug, Clone)]
struct ScheduledAttempt {
    arrival_ms: u64,
    order: u64,
    request_index: usize,
    attempt: u8,
}

impl PartialEq for ScheduledAttempt {
    fn eq(&self, other: &Self) -> bool {
        (self.arrival_ms, self.order, self.attempt)
            == (other.arrival_ms, other.order, other.attempt)
    }
}
impl Eq for ScheduledAttempt {}
impl PartialOrd for ScheduledAttempt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for ScheduledAttempt {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.arrival_ms, self.order, self.attempt).cmp(&(
            other.arrival_ms,
            other.order,
            other.attempt,
        ))
    }
}

pub fn simulate_provider_execution(
    requests: &[CandidateProviderRequest],
    profile: &ProviderExecutionProfile,
    input_usd_per_million: f64,
    output_usd_per_million: f64,
    seed: u64,
) -> (ProviderExecutionMetrics, Vec<ProviderAttemptTrace>) {
    let mut metrics = ProviderExecutionMetrics {
        logical_provider_requests: requests.len() as u64,
        ..Default::default()
    };
    if requests.is_empty() {
        return (metrics, Vec::new());
    }
    let mut pending = BinaryHeap::new();
    for (index, request) in requests.iter().enumerate() {
        pending.push(Reverse(ScheduledAttempt {
            arrival_ms: request.arrival_ms,
            order: index as u64,
            request_index: index,
            attempt: 0,
        }));
    }
    let rate_interval_ms = (60_000 / profile.max_requests_per_minute.max(1)).max(1);
    let mut next_rate_slot = 0u64;
    let mut active_finishes: BinaryHeap<Reverse<u64>> = BinaryHeap::new();
    let mut queue_waits = Vec::with_capacity(requests.len());
    let mut logical_latencies = BTreeMap::<usize, u64>::new();
    let mut trace = Vec::new();
    let mut last_time = requests.iter().map(|r| r.arrival_ms).min().unwrap_or(0);
    let mut order = requests.len() as u64;
    let mut tenant_requests = BTreeMap::<String, u64>::new();

    while let Some(Reverse(event)) = pending.pop() {
        let request = &requests[event.request_index];
        let mut start_ms = event.arrival_ms.max(next_rate_slot);
        while active_finishes
            .peek()
            .is_some_and(|Reverse(finish)| *finish <= start_ms)
        {
            active_finishes.pop();
        }
        while active_finishes.len() >= profile.max_concurrency {
            if let Some(Reverse(finish)) = active_finishes.pop() {
                start_ms = start_ms.max(finish).max(next_rate_slot);
            }
            while active_finishes
                .peek()
                .is_some_and(|Reverse(finish)| *finish <= start_ms)
            {
                active_finishes.pop();
            }
        }
        let wait_ms = start_ms.saturating_sub(event.arrival_ms);
        if wait_ms >= profile.client_queue_timeout_ms {
            metrics.queue_cancellations += 1;
            logical_latencies.insert(event.request_index, profile.client_queue_timeout_ms);
            trace.push(ProviderAttemptTrace {
                request_id: request.request_id.clone(),
                tenant_pseudonym: request.tenant_pseudonym.clone(),
                attempt: event.attempt,
                scheduled_ms: event.arrival_ms,
                started_ms: None,
                finished_ms: event.arrival_ms + profile.client_queue_timeout_ms,
                queue_wait_ms: profile.client_queue_timeout_ms,
                service_ms: 0,
                outcome: "cancelled_in_queue".into(),
                input_tokens_charged: 0,
                output_tokens_charged: 0,
            });
            metrics.failed_requests += 1;
            continue;
        }
        next_rate_slot = start_ms.saturating_add(rate_interval_ms);
        let token_count = request.input_tokens.saturating_add(request.output_tokens);
        let token_service = token_count
            .saturating_mul(1_000)
            .div_ceil(profile.tokens_per_second.max(1));
        let jitter = deterministic_value(seed, &request.request_id, event.attempt, 0)
            % profile.latency_jitter_ms.saturating_add(1).max(1);
        let nominal_service_ms = profile
            .median_service_latency_ms
            .saturating_add(token_service)
            .saturating_add(jitter);
        let throttled = deterministic_unit(seed, &request.request_id, event.attempt, 1)
            < profile.throttle_probability;
        let partial_failure = !throttled
            && deterministic_unit(seed, &request.request_id, event.attempt, 2)
                < profile.partial_failure_probability;
        let service_ms = if throttled { 40 } else { nominal_service_ms };
        let finish_ms = start_ms.saturating_add(service_ms);
        let timed_out = !throttled && nominal_service_ms > profile.provider_timeout_ms;
        active_finishes.push(Reverse(finish_ms));
        metrics.peak_in_flight = metrics
            .peak_in_flight
            .max(profile.max_concurrency.min(active_finishes.len()));
        if wait_ms > 0 {
            let queued = pending
                .iter()
                .filter(|Reverse(queued_event)| queued_event.arrival_ms <= start_ms)
                .count()
                + 1;
            metrics.peak_waiting = metrics.peak_waiting.max(queued);
        }
        metrics.attempts_started += 1;
        *tenant_requests
            .entry(request.tenant_pseudonym.clone())
            .or_default() += 1;
        metrics.queue_wait_total_ms = metrics.queue_wait_total_ms.saturating_add(wait_ms);
        metrics.execution_time_total_ms =
            metrics.execution_time_total_ms.saturating_add(service_ms);
        queue_waits.push(wait_ms);
        metrics.charged_input_tokens = metrics
            .charged_input_tokens
            .saturating_add(request.input_tokens);
        // Charge estimated output on every started attempt to avoid assuming failed calls are free.
        metrics.charged_output_tokens = metrics
            .charged_output_tokens
            .saturating_add(request.output_tokens);
        let attempt_cost = request.input_tokens as f64 * input_usd_per_million / 1_000_000.0
            + request.output_tokens as f64 * output_usd_per_million / 1_000_000.0;
        if event.attempt > 0 {
            metrics.retries += 1;
            metrics.retry_cost_usd += attempt_cost;
        }
        let outcome = if throttled {
            metrics.throttles += 1;
            "throttled"
        } else if timed_out {
            metrics.timeouts += 1;
            metrics.abandoned_provider_completions += 1;
            "timed_out_provider_continues"
        } else if partial_failure {
            metrics.partial_failures += 1;
            "partial_failure"
        } else {
            "success"
        };
        let retryable = throttled || timed_out || partial_failure;
        let retry_cutoff = if timed_out {
            start_ms.saturating_add(profile.provider_timeout_ms)
        } else {
            finish_ms
        };
        let logical_finish = if timed_out { retry_cutoff } else { finish_ms };
        if retryable && event.attempt < profile.max_retries {
            let backoff = profile
                .retry_backoff_ms
                .saturating_mul(1u64 << event.attempt.min(20));
            pending.push(Reverse(ScheduledAttempt {
                arrival_ms: retry_cutoff.saturating_add(backoff),
                order,
                request_index: event.request_index,
                attempt: event.attempt + 1,
            }));
            order += 1;
        } else if retryable {
            metrics.failed_requests += 1;
        } else {
            metrics.successful_requests += 1;
        }
        logical_latencies.insert(
            event.request_index,
            logical_finish.saturating_sub(request.arrival_ms),
        );
        last_time = last_time.max(logical_finish).max(finish_ms);
        trace.push(ProviderAttemptTrace {
            request_id: request.request_id.clone(),
            tenant_pseudonym: request.tenant_pseudonym.clone(),
            attempt: event.attempt,
            scheduled_ms: event.arrival_ms,
            started_ms: Some(start_ms),
            finished_ms: finish_ms,
            queue_wait_ms: wait_ms,
            service_ms,
            outcome: outcome.into(),
            input_tokens_charged: request.input_tokens,
            output_tokens_charged: request.output_tokens,
        });
    }
    metrics.provider_cost_usd = metrics.charged_input_tokens as f64 * input_usd_per_million
        / 1_000_000.0
        + metrics.charged_output_tokens as f64 * output_usd_per_million / 1_000_000.0;
    let mut latency_values: Vec<_> = logical_latencies.into_values().collect();
    latency_values.sort_unstable();
    queue_waits.sort_unstable();
    metrics.latency_p50_ms = percentile(&latency_values, 0.50);
    metrics.latency_p95_ms = percentile(&latency_values, 0.95);
    metrics.latency_p99_ms = percentile(&latency_values, 0.99);
    metrics.queue_wait_p50_ms = percentile(&queue_waits, 0.50);
    metrics.queue_wait_p95_ms = percentile(&queue_waits, 0.95);
    metrics.queue_wait_p99_ms = percentile(&queue_waits, 0.99);
    let span_seconds = last_time
        .saturating_sub(requests.iter().map(|r| r.arrival_ms).min().unwrap_or(0))
        .max(1) as f64
        / 1_000.0;
    metrics.throughput_requests_per_second = metrics.successful_requests as f64 / span_seconds;
    metrics.requests_by_tenant_pseudonym = tenant_requests;
    (metrics, trace)
}

fn percentile(values: &[u64], quantile: f64) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let index = ((values.len() as f64 * quantile).ceil() as usize)
        .saturating_sub(1)
        .min(values.len() - 1);
    values[index]
}

fn deterministic_value(seed: u64, id: &str, attempt: u8, lane: u64) -> u64 {
    let mut value = seed ^ (attempt as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ lane;
    for byte in id.bytes() {
        value ^= byte as u64;
        value = value.wrapping_mul(0x100000001b3);
    }
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58476d1ce4e5b9);
    value ^ (value >> 27)
}

fn deterministic_unit(seed: u64, id: &str, attempt: u8, lane: u64) -> f64 {
    (deterministic_value(seed, id, attempt, lane) as f64) / (u64::MAX as f64)
}
