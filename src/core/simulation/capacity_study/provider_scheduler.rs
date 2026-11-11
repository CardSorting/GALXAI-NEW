// [LAYER: CORE]
//! Multi-pool capacity scheduler with rate tokens, burst, priority, fairness, deadlines, and retries.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap};

use super::types::{ProviderPoolMetrics, ProviderPoolProfile};

#[derive(Debug, Clone)]
pub(super) struct ProviderTask {
    pub request_id: String,
    pub tenant_id: String,
    pub provider_pool: String,
    pub arrival_ms: u64,
    pub deadline_ms: u64,
    pub priority: u8,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub is_background: bool,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProviderAttemptEvent {
    pub request_id: String,
    pub tenant_pseudonym: String,
    pub provider_pool: String,
    pub attempt: u8,
    pub priority: u8,
    pub is_background: bool,
    pub scheduled_ms: u64,
    pub started_ms: Option<u64>,
    pub finished_ms: u64,
    pub queue_wait_ms: u64,
    pub service_ms: u64,
    pub input_tokens_charged: u64,
    pub output_tokens_charged: u64,
    pub outcome: String,
}

#[derive(Debug, Clone, Default)]
pub(super) struct ProviderRequestOutcome {
    pub success: bool,
    pub finish_ms: u64,
    pub queue_cancelled: bool,
    pub attempts: u64,
    pub service_ms: u64,
    pub queue_wait_ms: u64,
}

#[derive(Debug, Clone)]
struct PendingAttempt {
    task: ProviderTask,
    attempt: u8,
    scheduled_ms: u64,
    order: u64,
}

pub(super) struct ProviderPoolResult {
    pub metrics: ProviderPoolMetrics,
    pub events: Vec<ProviderAttemptEvent>,
    pub outcomes: HashMap<String, ProviderRequestOutcome>,
}

pub(super) fn schedule_pool(
    tasks: Vec<ProviderTask>,
    profile: &ProviderPoolProfile,
    seed: u64,
) -> ProviderPoolResult {
    let initial_count = tasks.len() as u64;
    let first_arrival = tasks.iter().map(|task| task.arrival_ms).min().unwrap_or(0);
    if tasks.is_empty() {
        return ProviderPoolResult {
            metrics: empty_metrics(&profile.name),
            events: Vec::new(),
            outcomes: HashMap::new(),
        };
    }
    let mut pending = Vec::new();
    for (index, task) in tasks.into_iter().enumerate() {
        pending.push(PendingAttempt {
            scheduled_ms: task.arrival_ms,
            task,
            attempt: 0,
            order: index as u64,
        });
    }
    let mut active: BinaryHeap<Reverse<(u64, u64)>> = BinaryHeap::new();
    let mut now = first_arrival;
    let mut last_refill = first_arrival;
    let burst = profile.burst_tokens.max(1) as f64;
    let mut tokens = burst;
    let rate = profile.requests_per_second.max(0.001);
    let mut events = Vec::new();
    let mut outcomes = HashMap::<String, ProviderRequestOutcome>::new();
    let mut attempt_queue_waits = Vec::new();
    let mut logical_latencies = Vec::new();
    let mut tenant_successes = BTreeMap::<String, u64>::new();
    let mut tenant_dispatches = BTreeMap::<String, u64>::new();
    let mut sequence = pending.len() as u64;
    let mut running = 0usize;
    let mut peak_concurrency = 0usize;
    let mut peak_queue = 0usize;
    let mut attempts_started = 0u64;
    let mut successes = 0u64;
    let mut failures = 0u64;
    let mut cancellations = 0u64;
    let mut retries = 0u64;
    let mut throttles = 0u64;
    let mut timeouts = 0u64;
    let mut service_total = 0u64;
    let mut queue_total = 0u64;
    let mut last_finish = first_arrival;
    let mut starvation_events = 0u64;

    while !pending.is_empty() || running > 0 {
        while active
            .peek()
            .is_some_and(|Reverse((finish, _))| *finish <= now)
        {
            active.pop();
            running = running.saturating_sub(1);
        }
        let mut expired = Vec::new();
        for (index, item) in pending.iter().enumerate() {
            if now >= item.task.deadline_ms {
                expired.push(index);
            }
        }
        for index in expired.into_iter().rev() {
            let item = pending.remove(index);
            let wait = item.task.deadline_ms.saturating_sub(item.task.arrival_ms);
            let outcome = outcomes.entry(item.task.request_id.clone()).or_default();
            outcome.success = false;
            outcome.finish_ms = item.task.deadline_ms;
            outcome.queue_cancelled = true;
            outcome.queue_wait_ms = outcome.queue_wait_ms.saturating_add(wait);
            cancellations += u64::from(item.attempt == 0);
            failures += 1;
            starvation_events += 1;
            events.push(ProviderAttemptEvent {
                request_id: item.task.request_id,
                tenant_pseudonym: item.task.tenant_id,
                provider_pool: profile.name.clone(),
                attempt: item.attempt,
                priority: item.task.priority,
                is_background: item.task.is_background,
                scheduled_ms: item.scheduled_ms,
                started_ms: None,
                finished_ms: item.task.deadline_ms,
                queue_wait_ms: wait,
                service_ms: 0,
                input_tokens_charged: 0,
                output_tokens_charged: 0,
                outcome: "cancelled_at_deadline".into(),
            });
        }
        if pending.is_empty() && running == 0 {
            break;
        }
        let elapsed = now.saturating_sub(last_refill) as f64 / 1_000.0;
        tokens = (tokens + elapsed * rate).min(burst);
        last_refill = now;
        if running < profile.max_concurrency && tokens >= 1.0 {
            let index = pending
                .iter()
                .enumerate()
                .filter(|(_, item)| item.scheduled_ms <= now)
                .min_by(|(_, left), (_, right)| {
                    right
                        .task
                        .priority
                        .cmp(&left.task.priority)
                        .then_with(|| {
                            tenant_dispatches
                                .get(&left.task.tenant_id)
                                .copied()
                                .unwrap_or(0)
                                .cmp(
                                    &tenant_dispatches
                                        .get(&right.task.tenant_id)
                                        .copied()
                                        .unwrap_or(0),
                                )
                        })
                        .then_with(|| left.scheduled_ms.cmp(&right.scheduled_ms))
                        .then_with(|| left.order.cmp(&right.order))
                })
                .map(|(index, _)| index);
            if let Some(index) = index {
                let item = pending.remove(index);
                let wait = now.saturating_sub(item.task.arrival_ms);
                tokens -= 1.0;
                let key = (&item.task.request_id, item.attempt);
                let jitter = draw(seed, key.0, key.1, 0)
                    % profile.latency_jitter_ms.saturating_add(1).max(1);
                let token_time = item
                    .task
                    .input_tokens
                    .saturating_add(item.task.output_tokens)
                    .saturating_mul(1_000)
                    .div_ceil(profile.tokens_per_second.max(1));
                let nominal_service = profile
                    .base_service_ms
                    .saturating_add(jitter)
                    .saturating_add(token_time);
                let in_outage = profile
                    .outage_start_ms
                    .zip(profile.outage_end_ms)
                    .is_some_and(|(start, end)| (start..end).contains(&now));
                let throttled = !in_outage
                    && unit(seed, &item.task.request_id, item.attempt, 1)
                        < profile.throttle_probability;
                let failed = in_outage
                    || unit(seed, &item.task.request_id, item.attempt, 2)
                        < profile.failure_probability;
                let service = if throttled { 35 } else { nominal_service };
                let finish = now.saturating_add(service);
                let timed_out = !throttled && nominal_service > profile.provider_timeout_ms;
                let missed_deadline = finish > item.task.deadline_ms;
                let outcome_name = if in_outage {
                    "provider_outage"
                } else if throttled {
                    throttles += 1;
                    "throttled"
                } else if timed_out {
                    timeouts += 1;
                    "provider_timeout_continues"
                } else if missed_deadline {
                    "completed_after_deadline"
                } else if failed {
                    "partial_failure"
                } else {
                    "success"
                };
                attempts_started += 1;
                running += 1;
                peak_concurrency = peak_concurrency.max(running);
                *tenant_dispatches
                    .entry(item.task.tenant_id.clone())
                    .or_default() += 1;
                active.push(Reverse((finish, sequence)));
                sequence += 1;
                queue_total = queue_total.saturating_add(wait);
                service_total = service_total.saturating_add(service);
                attempt_queue_waits.push(wait);
                let request_outcome = outcomes.entry(item.task.request_id.clone()).or_default();
                request_outcome.attempts += 1;
                request_outcome.service_ms = request_outcome.service_ms.saturating_add(service);
                request_outcome.queue_wait_ms = request_outcome.queue_wait_ms.saturating_add(wait);
                let retryable = in_outage || throttled || failed || timed_out;
                let cutoff = if timed_out {
                    now.saturating_add(profile.provider_timeout_ms)
                } else {
                    finish
                };
                if retryable && item.attempt < profile.max_retries {
                    retries += 1;
                    let delay = profile
                        .retry_backoff_ms
                        .saturating_mul(1u64 << item.attempt.min(20));
                    pending.push(PendingAttempt {
                        task: item.task.clone(),
                        attempt: item.attempt + 1,
                        scheduled_ms: cutoff.saturating_add(delay),
                        order: sequence,
                    });
                    sequence += 1;
                } else {
                    let success = !retryable && !missed_deadline;
                    if success {
                        successes += 1;
                        *tenant_successes
                            .entry(item.task.tenant_id.clone())
                            .or_default() += 1;
                    } else {
                        failures += 1;
                    }
                    request_outcome.success = success;
                    request_outcome.finish_ms = if timed_out || missed_deadline {
                        item.task.deadline_ms
                    } else {
                        finish
                    };
                    logical_latencies.push(
                        request_outcome
                            .finish_ms
                            .saturating_sub(item.task.arrival_ms),
                    );
                }
                last_finish = last_finish.max(finish);
                events.push(ProviderAttemptEvent {
                    request_id: item.task.request_id,
                    tenant_pseudonym: item.task.tenant_id,
                    provider_pool: profile.name.clone(),
                    attempt: item.attempt,
                    priority: item.task.priority,
                    is_background: item.task.is_background,
                    scheduled_ms: item.scheduled_ms,
                    started_ms: Some(now),
                    finished_ms: finish,
                    queue_wait_ms: wait,
                    service_ms: service,
                    input_tokens_charged: item.task.input_tokens,
                    output_tokens_charged: item.task.output_tokens,
                    outcome: outcome_name.into(),
                });
                peak_queue = peak_queue.max(pending.len());
                continue;
            }
        }

        let next_arrival = pending
            .iter()
            .map(|item| item.scheduled_ms)
            .filter(|arrival| *arrival > now)
            .min();
        let next_deadline = pending
            .iter()
            .map(|item| item.task.deadline_ms)
            .filter(|deadline| *deadline > now)
            .min();
        let next_finish = active
            .peek()
            .map(|Reverse((finish, _))| *finish)
            .filter(|finish| *finish > now);
        let token_wait_ms =
            if !pending.is_empty() && running < profile.max_concurrency && tokens < 1.0 {
                Some(
                    now.saturating_add((((1.0 - tokens) / rate) * 1_000.0).ceil() as u64)
                        .max(now + 1),
                )
            } else {
                None
            };
        let next = [next_arrival, next_deadline, next_finish, token_wait_ms]
            .into_iter()
            .flatten()
            .min();
        if let Some(next) = next {
            now = next.max(now + 1);
        } else {
            break;
        }
    }

    logical_latencies.sort_unstable();
    attempt_queue_waits.sort_unstable();
    let span_ms = last_finish.saturating_sub(first_arrival).max(1);
    let fairness = jain_index(
        tenant_dispatches
            .keys()
            .map(|tenant| tenant_successes.get(tenant).copied().unwrap_or(0))
            .collect(),
    );
    ProviderPoolResult {
        metrics: ProviderPoolMetrics {
            provider_pool: profile.name.clone(),
            initial_provider_requests: initial_count,
            provider_attempts_started: attempts_started,
            provider_requests_succeeded: successes,
            provider_requests_failed: failures,
            provider_requests_cancelled: cancellations,
            retries,
            throttles,
            timeouts,
            queue_wait_total_ms: queue_total,
            queue_wait_p50_ms: percentile(&attempt_queue_waits, 0.50),
            queue_wait_p95_ms: percentile(&attempt_queue_waits, 0.95),
            queue_wait_p99_ms: percentile(&attempt_queue_waits, 0.99),
            service_time_total_ms: service_total,
            request_latency_p50_ms: percentile(&logical_latencies, 0.50),
            request_latency_p95_ms: percentile(&logical_latencies, 0.95),
            request_latency_p99_ms: percentile(&logical_latencies, 0.99),
            peak_queue_depth: peak_queue,
            peak_concurrency,
            throughput_per_second: successes as f64 / (span_ms as f64 / 1_000.0),
            fairness_jain_index: fairness,
            starvation_events,
        },
        events,
        outcomes,
    }
}

fn empty_metrics(name: &str) -> ProviderPoolMetrics {
    ProviderPoolMetrics {
        provider_pool: name.into(),
        initial_provider_requests: 0,
        provider_attempts_started: 0,
        provider_requests_succeeded: 0,
        provider_requests_failed: 0,
        provider_requests_cancelled: 0,
        retries: 0,
        throttles: 0,
        timeouts: 0,
        queue_wait_total_ms: 0,
        queue_wait_p50_ms: 0,
        queue_wait_p95_ms: 0,
        queue_wait_p99_ms: 0,
        service_time_total_ms: 0,
        request_latency_p50_ms: 0,
        request_latency_p95_ms: 0,
        request_latency_p99_ms: 0,
        peak_queue_depth: 0,
        peak_concurrency: 0,
        throughput_per_second: 0.0,
        fairness_jain_index: 1.0,
        starvation_events: 0,
    }
}

fn draw(seed: u64, id: &str, attempt: u8, lane: u64) -> u64 {
    let mut value = seed ^ (attempt as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ lane;
    for byte in id.bytes() {
        value = (value ^ byte as u64).wrapping_mul(0x100000001b3);
    }
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58476d1ce4e5b9);
    value ^ (value >> 27)
}

fn unit(seed: u64, id: &str, attempt: u8, lane: u64) -> f64 {
    draw(seed, id, attempt, lane) as f64 / u64::MAX as f64
}

fn percentile(values: &[u64], quantile: f64) -> u64 {
    if values.is_empty() {
        return 0;
    }
    values[((values.len() as f64 * quantile).ceil() as usize)
        .saturating_sub(1)
        .min(values.len() - 1)]
}

fn jain_index(values: Vec<u64>) -> f64 {
    if values.is_empty() {
        return 1.0;
    }
    let sum: f64 = values.iter().map(|value| *value as f64).sum();
    let squares: f64 = values.iter().map(|value| (*value as f64).powi(2)).sum();
    if squares == 0.0 {
        1.0
    } else {
        sum.powi(2) / (values.len() as f64 * squares)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> ProviderPoolProfile {
        ProviderPoolProfile {
            name: "test_pool".into(),
            max_concurrency: 1,
            requests_per_second: 100.0,
            burst_tokens: 20,
            base_service_ms: 100,
            latency_jitter_ms: 0,
            tokens_per_second: 10_000,
            provider_timeout_ms: 1_000,
            throttle_probability: 0.0,
            failure_probability: 0.0,
            outage_start_ms: None,
            outage_end_ms: None,
            max_retries: 0,
            retry_backoff_ms: 25,
        }
    }

    fn task(id: &str, tenant: &str, arrival_ms: u64) -> ProviderTask {
        ProviderTask {
            request_id: id.into(),
            tenant_id: tenant.into(),
            provider_pool: "test_pool".into(),
            arrival_ms,
            deadline_ms: arrival_ms + 2_000,
            priority: 1,
            input_tokens: 10,
            output_tokens: 10,
            is_background: false,
        }
    }

    #[test]
    fn concurrency_rate_deadlines_and_fairness_are_deterministic() {
        let tasks = (0..8)
            .map(|index| {
                task(
                    &format!("r{index}"),
                    if index % 2 == 0 {
                        "tenant_a"
                    } else {
                        "tenant_b"
                    },
                    0,
                )
            })
            .collect::<Vec<_>>();
        let first = schedule_pool(tasks.clone(), &profile(), 13);
        let repeat = schedule_pool(tasks, &profile(), 13);
        assert_eq!(first.metrics, repeat.metrics);
        assert_eq!(first.events, repeat.events);
        assert_eq!(first.metrics.provider_requests_succeeded, 8);
        assert_eq!(first.metrics.peak_concurrency, 1);
        assert_eq!(first.metrics.fairness_jain_index, 1.0);
        assert!(first.events.iter().all(|event| event.finished_ms <= 2_000));
    }

    #[test]
    fn token_bucket_burst_and_priority_are_enforced() {
        let mut limited = profile();
        limited.requests_per_second = 1.0;
        limited.burst_tokens = 1;
        let mut low = task("low", "tenant_a", 0);
        low.deadline_ms = 5_000;
        low.priority = 1;
        let mut high = task("high", "tenant_b", 0);
        high.deadline_ms = 5_000;
        high.priority = 2;
        let mut third = task("third", "tenant_c", 0);
        third.deadline_ms = 5_000;
        let result = schedule_pool(vec![low, third, high], &limited, 16);
        let started = result
            .events
            .iter()
            .filter_map(|event| {
                event
                    .started_ms
                    .map(|start| (event.request_id.as_str(), start))
            })
            .collect::<Vec<_>>();
        assert_eq!(started.first().map(|(id, _)| *id), Some("high"));
        let starts = started.iter().map(|(_, time)| *time).collect::<Vec<_>>();
        assert!(starts.windows(2).all(|pair| pair[1] - pair[0] >= 1_000));
        assert_eq!(result.metrics.peak_concurrency, 1);
    }

    #[test]
    fn outage_retries_are_charged_and_deadline_cancellation_is_recorded() {
        let mut constrained = profile();
        constrained.outage_start_ms = Some(0);
        constrained.outage_end_ms = Some(1_000);
        constrained.max_retries = 1;
        constrained.retry_backoff_ms = 10;
        let result = schedule_pool(vec![task("outage", "tenant_a", 0)], &constrained, 14);
        assert_eq!(result.metrics.retries, 1);
        assert_eq!(result.metrics.provider_requests_failed, 1);
        assert_eq!(result.events.len(), 2);
        assert!(result
            .events
            .iter()
            .all(|event| event.outcome == "provider_outage"));
        assert_eq!(result.metrics.provider_requests_cancelled, 0);

        constrained.max_concurrency = 1;
        constrained.outage_start_ms = None;
        constrained.outage_end_ms = None;
        constrained.failure_probability = 1.0;
        constrained.max_retries = 0;
        let mut expired = task("expired", "tenant_b", 0);
        expired.deadline_ms = 1;
        let result = schedule_pool(vec![task("long", "tenant_a", 0), expired], &constrained, 15);
        assert!(result.metrics.provider_requests_cancelled >= 1);
        assert!(result.metrics.starvation_events >= 1);
    }
}
