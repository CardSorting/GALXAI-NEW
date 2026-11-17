// [LAYER: CORE]
//! Matched workload execution and per-resource capacity accounting.

use std::collections::HashMap;

use crate::core::simulation::capacity_study::accounting::{
    bottleneck, ledger, max_sustainable_rate, ResourceDemand,
};
use crate::core::simulation::capacity_study::provider_scheduler::{
    schedule_pool, ProviderAttemptEvent, ProviderRequestOutcome, ProviderTask,
};
use crate::core::simulation::capacity_study::resource_scheduler::{
    schedule_resource_stage, StageTask,
};
use crate::domain::causal_trace::{CausalOperation, OperationTreatment};
use crate::domain::simulation::{ExecutionStrategy, SimulationReport, SyntheticRequest};

use super::runner::{
    arrival_ms, direct_provider_baseline, percentile, prepare_existing, ratio, tenant_pseudonym,
    SLO_ERROR_PERCENT, SLO_P95_MS,
};
use super::types::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn evaluate_prepared(
    seed: u64,
    profile: &CapacityProfile,
    config: &CapacityStudyConfig,
    _workload: &str,
    workload_name: &str,
    target_requests: Vec<SyntheticRequest>,
    background_requests: Option<Vec<SyntheticRequest>>,
    target_strategy: ExecutionStrategy,
    _background_strategy: ExecutionStrategy,
    candidate_name: &str,
    offered_rps: f64,
    competing_rps: f64,
    _increasing: bool,
) -> (CapacityRun, Vec<ProviderAttemptEvent>) {
    let target = prepare_existing(target_requests, workload_name, seed, target_strategy);
    let background = background_requests
        .map(|requests| prepare_existing(requests, workload_name, seed + 1, _background_strategy));
    let all = std::iter::once(&target)
        .chain(background.iter())
        .collect::<Vec<_>>();
    let mut request_map = HashMap::<String, SyntheticRequest>::new();
    let mut report_map = HashMap::<String, &SimulationReport>::new();
    let mut leader_by_request = HashMap::<String, String>::new();
    let mut latest_key = HashMap::<(String, String), String>::new();
    let mut tasks = Vec::<ProviderTask>::new();
    let mut db_ops_by_request = HashMap::<String, f64>::new();
    let mut provider_request_ids = std::collections::HashSet::new();
    for prepared in &all {
        for request in &prepared.requests {
            request_map.insert(request.request_id.clone(), request.clone());
            report_map.insert(request.request_id.clone(), &prepared.report);
        }
        for event in &prepared.report.causal_trace {
            let key = (event.tenant_id.clone(), event.execution_identity.clone());
            match event.operation {
                CausalOperation::ProviderAttempt => {
                    if let Some(request) = request_map.get(&event.request_id) {
                        let pool_name = if request.payload_bytes > 64 * 1024
                            && profile.provider_pools.len() > 1
                        {
                            profile.provider_pools[1].name.clone()
                        } else {
                            profile.provider_pools[0].name.clone()
                        };
                        tasks.push(ProviderTask {
                            request_id: event.request_id.clone(),
                            tenant_id: tenant_pseudonym(&event.tenant_id),
                            provider_pool: pool_name,
                            arrival_ms: arrival_ms(request),
                            deadline_ms: arrival_ms(request)
                                .saturating_add(profile.request_deadline_ms),
                            priority: 1,
                            input_tokens: 900 + (request.payload_bytes / 256) as u64,
                            output_tokens: 300 + request.expected_tokens as u64,
                            is_background: prepared.is_background,
                        });
                        provider_request_ids.insert(event.request_id.clone());
                        leader_by_request
                            .insert(event.request_id.clone(), event.request_id.clone());
                        latest_key.insert(key, event.request_id.clone());
                    }
                }
                CausalOperation::SingleFlightLeader => {
                    latest_key.insert(key, event.request_id.clone());
                    leader_by_request.insert(event.request_id.clone(), event.request_id.clone());
                }
                CausalOperation::SingleFlightWaiter => {
                    let leader = event
                        .causal_group
                        .as_ref()
                        .and_then(|group| group.strip_prefix("singleflight:run_leader_"))
                        .map(str::to_string)
                        .or_else(|| latest_key.get(&key).cloned());
                    if let Some(leader) = leader {
                        leader_by_request.insert(event.request_id.clone(), leader);
                    }
                }
                CausalOperation::CacheHit => {
                    if let Some(leader) = latest_key.get(&key) {
                        leader_by_request.insert(event.request_id.clone(), leader.clone());
                    }
                }
                CausalOperation::DatabaseRead | CausalOperation::DatabaseWrite
                    if matches!(
                        event.treatment,
                        OperationTreatment::Executed | OperationTreatment::Consolidated
                    ) =>
                {
                    *db_ops_by_request
                        .entry(event.request_id.clone())
                        .or_default() += event.quantity.max(1) as f64;
                }
                _ => {}
            }
        }
    }
    let mut stage_tasks = Vec::new();
    for request in request_map.values() {
        let report = report_map[&request.request_id];
        let is_optimized = report.strategy != ExecutionStrategy::DirectExecution;
        let stage_service = ((profile.baseline_cpu_ms_per_request
            + if is_optimized {
                profile.cache_lookup_cpu_ms
            } else {
                0.0
            })
            / profile.app_cpu_cores.max(0.001))
        .ceil() as u64;
        stage_tasks.push(StageTask {
            id: request.request_id.clone(),
            tenant_id: request.tenant_id.clone(),
            arrival_ms: arrival_ms(request),
            deadline_ms: arrival_ms(request) + profile.request_deadline_ms,
            service_ms: stage_service,
            priority: 1,
        });
    }
    let cpu_stage = schedule_resource_stage(
        stage_tasks,
        profile.app_cpu_cores.ceil() as usize,
        f64::INFINITY,
        usize::MAX / 4,
    );
    let mut db_tasks = Vec::new();
    for request in request_map.values() {
        let operations = db_ops_by_request
            .get(&request.request_id)
            .copied()
            .unwrap_or(0.0);
        if operations > 0.0 {
            let ready = cpu_stage
                .outcomes
                .get(&request.request_id)
                .map(|o| o.finish_ms)
                .unwrap_or(arrival_ms(request));
            db_tasks.push(StageTask {
                id: request.request_id.clone(),
                tenant_id: request.tenant_id.clone(),
                arrival_ms: ready,
                deadline_ms: arrival_ms(request) + profile.request_deadline_ms,
                service_ms: (operations * profile.database_ms_per_operation).ceil() as u64,
                priority: 1,
            });
        }
    }
    let db_stage = schedule_resource_stage(
        db_tasks,
        profile.database_connections,
        profile.database_ops_per_second,
        profile.database_connections,
    );
    let mut net_tasks = Vec::new();
    for request in request_map.values() {
        let ready = db_stage
            .outcomes
            .get(&request.request_id)
            .or_else(|| cpu_stage.outcomes.get(&request.request_id))
            .map(|o| o.finish_ms)
            .unwrap_or(arrival_ms(request));
        let bytes = profile
            .ingress_bytes_per_request
            .saturating_add(profile.provider_payload_bytes)
            .saturating_add(profile.egress_bytes_per_request);
        let service_ms = (bytes as f64 / (profile.network_mbps * 125.0)).ceil() as u64;
        net_tasks.push(StageTask {
            id: request.request_id.clone(),
            tenant_id: request.tenant_id.clone(),
            arrival_ms: ready,
            deadline_ms: arrival_ms(request) + profile.request_deadline_ms,
            service_ms,
            priority: 1,
        });
    }
    let net_stage = schedule_resource_stage(net_tasks, 1, f64::INFINITY, usize::MAX / 4);
    for task in &mut tasks {
        if let Some(stage) = net_stage.outcomes.get(&task.request_id) {
            task.arrival_ms = stage.finish_ms;
        }
    }
    let mut provider_metrics = Vec::new();
    let mut trace = Vec::new();
    let mut provider_outcomes = HashMap::<String, ProviderRequestOutcome>::new();
    for pool in &profile.provider_pools {
        let pool_tasks = tasks
            .iter()
            .filter(|task| task.provider_pool == pool.name)
            .cloned()
            .collect();
        let result = schedule_pool(pool_tasks, pool, seed);
        provider_metrics.push(result.metrics);
        trace.extend(result.events);
        provider_outcomes.extend(result.outcomes);
    }
    let mut successful_ids = std::collections::HashSet::<String>::new();
    let mut finishes = HashMap::<String, u64>::new();
    let mut latencies = Vec::new();
    for request in request_map.values() {
        let stage_ok = [
            cpu_stage.outcomes.get(&request.request_id),
            db_stage.outcomes.get(&request.request_id),
            net_stage.outcomes.get(&request.request_id),
        ]
        .into_iter()
        .flatten()
        .all(|outcome| outcome.success);
        let leader = leader_by_request.get(&request.request_id).cloned();
        let (ok, finish) = if provider_request_ids.contains(&request.request_id) {
            provider_outcomes
                .get(&request.request_id)
                .map(|o| (o.success, o.finish_ms))
                .unwrap_or((false, arrival_ms(request) + profile.request_deadline_ms))
        } else if let Some(leader_id) = leader {
            if provider_request_ids.contains(&leader_id) {
                provider_outcomes
                    .get(&leader_id)
                    .map(|o| (o.success, o.finish_ms))
                    .unwrap_or((false, arrival_ms(request) + profile.request_deadline_ms))
            } else {
                (true, arrival_ms(request))
            }
        } else {
            (true, arrival_ms(request))
        };
        let ok = ok && stage_ok;
        if ok {
            successful_ids.insert(request.request_id.clone());
        }
        let finish = finish.max(
            net_stage
                .outcomes
                .get(&request.request_id)
                .map(|o| o.finish_ms)
                .unwrap_or(arrival_ms(request)),
        );
        finishes.insert(request.request_id.clone(), finish);
        latencies.push(finish.saturating_sub(arrival_ms(request)));
    }
    latencies.sort_unstable();
    let target_total = target.requests.len() as u64;
    let background_total = background
        .as_ref()
        .map(|b| b.requests.len() as u64)
        .unwrap_or(0);
    let target_done = target
        .requests
        .iter()
        .filter(|r| successful_ids.contains(&r.request_id))
        .count() as u64;
    let background_done = background
        .as_ref()
        .map(|b| {
            b.requests
                .iter()
                .filter(|r| successful_ids.contains(&r.request_id))
                .count() as u64
        })
        .unwrap_or(0);
    let all_requests = request_map.values().collect::<Vec<_>>();
    let direct_baseline = direct_provider_baseline(
        &target.requests,
        background
            .as_ref()
            .map(|b| b.requests.as_slice())
            .unwrap_or(&[]),
        profile,
        seed,
    );
    let direct_background_done = direct_baseline.background_completed;
    let additional_work = background_done as i64 - direct_background_done as i64;
    let additional_work_count = additional_work.max(0) as f64;
    let window = all_requests
        .iter()
        .map(|r| r.arrival_tick)
        .max()
        .unwrap_or(0)
        .saturating_sub(
            all_requests
                .iter()
                .map(|r| r.arrival_tick)
                .min()
                .unwrap_or(0),
        )
        .saturating_mul(10)
        .saturating_add(profile.request_deadline_ms)
        .max(1);
    let useful_seconds = window as f64 / 1_000.0;
    let successful_service = trace
        .iter()
        .filter(|event| {
            event.outcome == "success"
                && event.attempt == 0
                && successful_ids.contains(&event.request_id)
        })
        .map(|event| event.service_ms as f64)
        .sum::<f64>();
    let started_service = trace
        .iter()
        .filter(|event| event.started_ms.is_some())
        .map(|event| event.service_ms as f64)
        .sum::<f64>();
    let redundant_service = (started_service - successful_service).max(0.0);
    let provider_capacity = profile
        .provider_pools
        .iter()
        .enumerate()
        .filter(|(pool_index, _)| {
            all_requests.iter().any(|request| {
                let assigned =
                    if request.payload_bytes > 64 * 1024 && profile.provider_pools.len() > 1 {
                        1
                    } else {
                        0
                    };
                assigned == *pool_index
            })
        })
        .map(|(_, pool)| pool.max_concurrency as f64 * window as f64)
        .sum::<f64>();
    let direct_provider =
        if candidate_name == "A_direct_execution" || tasks.len() >= all_requests.len() {
            successful_service + redundant_service
        } else {
            direct_baseline.provider_service_ms as f64
        };
    let cpu_capacity = profile.app_cpu_cores * window as f64 * 1_000.0;
    let db_capacity = profile.database_ops_per_second * useful_seconds;
    let network_capacity = profile.network_mbps * 125_000.0 * useful_seconds;
    let storage_capacity = profile.storage_ops_per_second * useful_seconds;
    let memory_capacity = profile.app_memory_mib * 1_024.0 * 1_024.0 * window as f64;
    let optimized_request_count = report_map
        .values()
        .filter(|report| report.strategy != ExecutionStrategy::DirectExecution)
        .count();
    let optimized = optimized_request_count > 0;
    let cache_overhead = if optimized {
        optimized_request_count as f64 * profile.cache_lookup_cpu_ms
    } else {
        0.0
    };
    let cpu_useful = successful_ids.len() as f64 * profile.baseline_cpu_ms_per_request;
    let cpu_redundant =
        (all_requests.len() - successful_ids.len()) as f64 * profile.baseline_cpu_ms_per_request;
    let cpu = ledger(
        "cpu",
        "core-ms",
        cpu_capacity,
        ResourceDemand {
            useful: cpu_useful,
            redundant: cpu_redundant,
            galx: cache_overhead,
            offered: (all_requests.len() as f64 * profile.baseline_cpu_ms_per_request)
                + cache_overhead,
        },
        all_requests.len() as f64 * profile.baseline_cpu_ms_per_request,
        additional_work_count * profile.baseline_cpu_ms_per_request,
    );
    let db_total = db_ops_by_request.values().sum::<f64>();
    let db_useful = db_ops_by_request
        .iter()
        .filter(|(id, _)| successful_ids.contains(*id))
        .map(|(_, v)| *v)
        .sum::<f64>();
    let db = ledger(
        "database",
        "operations",
        db_capacity,
        ResourceDemand {
            useful: db_useful,
            redundant: (db_total - db_useful).max(0.0),
            galx: 0.0,
            offered: db_total,
        },
        db_total,
        additional_work_count * (db_total / all_requests.len().max(1) as f64),
    );
    let provider = ledger(
        "provider",
        "slot-ms",
        provider_capacity,
        ResourceDemand {
            useful: successful_service.min(provider_capacity),
            redundant: redundant_service,
            galx: 0.0,
            offered: (successful_service + redundant_service),
        },
        direct_provider,
        additional_work_count * (direct_provider / all_requests.len().max(1) as f64),
    );
    let successful_provider_transfers = trace
        .iter()
        .filter(|event| {
            event.started_ms.is_some()
                && event.attempt == 0
                && event.outcome == "success"
                && successful_ids.contains(&event.request_id)
        })
        .count() as f64;
    let redundant_provider_transfers = trace
        .iter()
        .filter(|event| {
            event.started_ms.is_some()
                && (event.attempt > 0
                    || event.outcome != "success"
                    || !successful_ids.contains(&event.request_id))
        })
        .count() as f64;
    let successful_logical_count = successful_ids.len() as f64;
    let failed_logical_count = (all_requests.len() - successful_ids.len()) as f64;
    let network_bytes = all_requests.len() as f64 * profile.ingress_bytes_per_request as f64
        + successful_logical_count * profile.egress_bytes_per_request as f64
        + trace
            .iter()
            .filter(|event| event.started_ms.is_some())
            .count() as f64
            * profile.provider_payload_bytes as f64
        + optimized_request_count as f64 * 64.0;
    let network = ledger(
        "network",
        "bytes",
        network_capacity,
        ResourceDemand {
            useful: successful_logical_count
                * (profile.ingress_bytes_per_request + profile.egress_bytes_per_request) as f64
                + successful_provider_transfers * profile.provider_payload_bytes as f64,
            redundant: failed_logical_count * profile.ingress_bytes_per_request as f64
                + redundant_provider_transfers * profile.provider_payload_bytes as f64,
            galx: if optimized {
                optimized_request_count as f64 * 64.0
            } else {
                0.0
            },
            offered: network_bytes,
        },
        if candidate_name == "A_direct_execution" {
            network_bytes
        } else {
            all_requests.len() as f64
                * (profile.ingress_bytes_per_request
                    + profile.provider_payload_bytes
                    + profile.egress_bytes_per_request) as f64
        },
        additional_work_count
            * (profile.ingress_bytes_per_request
                + profile.provider_payload_bytes
                + profile.egress_bytes_per_request) as f64,
    );
    let memory_demand = if optimized {
        optimized_request_count as f64
            * profile.cache_entry_kib
            * 1_024.0
            * profile.cache_ttl_ms as f64
    } else {
        0.0
    };
    let memory = ledger(
        "memory",
        "byte-ms",
        memory_capacity,
        ResourceDemand {
            useful: 0.0,
            redundant: 0.0,
            galx: memory_demand,
            offered: memory_demand,
        },
        0.0,
        0.0,
    );
    let storage_demand = if candidate_name == "E_full_galx_reference" {
        all_requests.len() as f64 * profile.storage_ops_per_request
    } else {
        0.0
    };
    let storage = ledger(
        "storage",
        "operations",
        storage_capacity,
        ResourceDemand {
            useful: 0.0,
            redundant: 0.0,
            galx: storage_demand,
            offered: storage_demand,
        },
        0.0,
        0.0,
    );
    let resources = vec![provider, cpu, db, network, memory, storage];
    let maximum_request_latency_p95_ms = percentile(&latencies, 0.95);
    let maximum_request_latency_p50_ms = percentile(&latencies, 0.50);
    let maximum_request_latency_p99_ms = percentile(&latencies, 0.99);
    let loads = resources
        .iter()
        .map(|r| {
            (
                r.resource.clone(),
                r.useful_work_consumption
                    + r.redundant_work_consumption
                    + r.galx_overhead_consumption,
                r.provisioned_capacity,
            )
        })
        .collect::<Vec<_>>();
    let primary_bottleneck_after = bottleneck(&loads);
    let db_per_req = db_total / all_requests.len().max(1) as f64;
    let bytes_per_req = (profile.ingress_bytes_per_request + profile.egress_bytes_per_request)
        as f64
        + (tasks.len() as f64 / all_requests.len().max(1) as f64)
            * profile.provider_payload_bytes as f64
        + if optimized {
            optimized_request_count as f64 / all_requests.len().max(1) as f64 * 64.0
        } else {
            0.0
        };
    let mut rate_constraints = Vec::new();
    for pool in &profile.provider_pools {
        let fraction = tasks
            .iter()
            .filter(|task| task.provider_pool == pool.name)
            .count() as f64
            / all_requests.len().max(1) as f64;
        if fraction > 0.0 {
            let capacity_rate = (pool.max_concurrency as f64 * 1_000.0
                / pool.base_service_ms.max(1) as f64)
                .min(pool.requests_per_second);
            rate_constraints.push((format!("provider:{}", pool.name), fraction, capacity_rate));
        }
    }
    rate_constraints.extend([
        (
            "cpu".to_string(),
            profile.baseline_cpu_ms_per_request
                + if optimized {
                    profile.cache_lookup_cpu_ms
                } else {
                    0.0
                },
            profile.app_cpu_cores * 1_000.0,
        ),
        (
            "database".to_string(),
            db_per_req,
            profile.database_ops_per_second,
        ),
        (
            "network".to_string(),
            bytes_per_req,
            profile.network_mbps * 125_000.0,
        ),
        (
            "storage".to_string(),
            if candidate_name == "E_full_galx_reference" {
                profile.storage_ops_per_request
            } else {
                0.0
            },
            profile.storage_ops_per_second,
        ),
        (
            "memory".to_string(),
            if optimized {
                profile.cache_entry_kib * 1_024.0 * profile.cache_ttl_ms as f64
            } else {
                0.0
            },
            profile.app_memory_mib * 1_024.0 * 1_024.0 * 1_000.0,
        ),
    ]);
    let provider_load_per_req = rate_constraints.clone();
    let (limiting_resource, estimated_max_sustainable_useful_rps) =
        max_sustainable_rate(&provider_load_per_req);
    let total_done = target_done + background_done;
    let error_count = target_total + background_total - total_done;
    let provider_attempts = trace.iter().filter(|e| e.started_ms.is_some()).count() as u64;
    let avoided =
        target_total.saturating_sub(target.report.executions.direct_executed_requests as u64);
    let provider_cost = trace
        .iter()
        .map(|e| {
            (e.input_tokens_charged as f64 * 2.0 + e.output_tokens_charged as f64 * 10.0)
                / 1_000_000.0
        })
        .sum::<f64>();
    let direct_cost = all_requests
        .iter()
        .map(|request| {
            let input_tokens = 900_u64.saturating_add((request.payload_bytes / 256) as u64);
            let output_tokens = 300_u64.saturating_add(request.expected_tokens as u64);
            (input_tokens as f64 * 2.0 + output_tokens as f64 * 10.0) / 1_000_000.0
        })
        .sum::<f64>();
    let provider_savings = direct_cost - provider_cost;
    let galx_cost = if optimized {
        optimized_request_count as f64 * 0.000002
            + 75.0 * optimized_request_count as f64 / 1_000_000.0
    } else {
        0.0
    };
    let resource_useful_total = resources
        .iter()
        .map(|r| r.useful_work_consumption)
        .sum::<f64>();
    let capacity_headroom_released = resource_useful_total > 0.0
        && resources
            .iter()
            .any(|r| r.capacity_released_vs_direct > 0.0);
    let net_savings = provider_savings - galx_cost;
    let value_count = additional_work_count * config.capacity_value_per_additional_request_usd;
    let run = CapacityRun {
        workload: workload_name.into(), profile: profile.name.clone(), configuration: candidate_name.into(),
        demand_mode: if competing_rps > 0.0 { "constant_demand_with_competition" } else { "increasing_demand" }.into(),
        offered_target_rps: offered_rps, target_requests: target_total, competing_requests: background_total,
        target_useful_completed: target_done, competing_useful_completed: background_done, total_useful_completed: total_done,
        failed_or_deadline_requests: error_count, useful_throughput_per_second: total_done as f64 / useful_seconds,
        estimated_max_sustainable_useful_rps, limiting_resource, additional_competing_useful_requests_vs_direct: additional_work,
        maximum_request_latency_p50_ms, maximum_request_latency_p95_ms, maximum_request_latency_p99_ms,
        peak_queue_depth: provider_metrics.iter().map(|m| m.peak_queue_depth).chain([cpu_stage.peak_queue_depth, db_stage.peak_queue_depth, net_stage.peak_queue_depth]).max().unwrap_or(0),
        cpu_queue_wait_total_ms: cpu_stage.queue_wait_total_ms,
        database_queue_wait_total_ms: db_stage.queue_wait_total_ms,
        network_queue_wait_total_ms: net_stage.queue_wait_total_ms,
        provider_pools: provider_metrics, resources,
        primary_bottleneck_before: bottleneck(&[
            ("provider".into(), direct_provider, provider_capacity),
            ("cpu".into(), all_requests.len() as f64 * profile.baseline_cpu_ms_per_request, cpu_capacity),
            ("database".into(), db_total, db_capacity),
            ("network".into(), network_bytes, network_capacity),
        ]), primary_bottleneck_after,
        capacity_headroom_released,
        additional_useful_work_observed: additional_work > 0,
        saturation_gate_passed: maximum_request_latency_p95_ms <= SLO_P95_MS && ratio(error_count, (target_total + background_total).max(1)) <= SLO_ERROR_PERCENT,
        provider_savings_usd: provider_savings, database_savings_usd: 0.0,
        capacity_value_usd: value_count, deferred_expansion_value_usd: 0.0, galx_cost_usd: galx_cost,
        net_direct_savings_usd: net_savings, modeled_total_value_usd: net_savings + value_count,
        value_counting_note: "Provider expenditure and capacity value use separate ledgers; the hypothetical portfolio envelope records $0 realized savings.".into(),
    };
    let _ = (provider_attempts, avoided, rate_constraints);
    (run, trace)
}
