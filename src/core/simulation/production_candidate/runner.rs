// [LAYER: CORE]
//! Matched workload comparison for minimum viable production candidates.

use std::collections::BTreeMap;

use crate::core::simulation::engine::SimulationEngine;
use crate::core::simulation::production_candidate::economics::candidate_cost;
use crate::core::simulation::production_candidate::provider::{
    simulate_provider_execution, CandidateProviderRequest,
};
use crate::core::simulation::production_study::materialize_population;
use crate::core::simulation::workload::WorkloadGenerator;
use crate::domain::causal_trace::CausalOperation;
use crate::domain::commission12::{Commission12Profile, NormalizedReplayRecord};
use crate::domain::simulation::{
    ExecutionStrategy, FaultInjectionConfig, ResourceLimits, SimulationReport, SyntheticCostModel,
    SyntheticRequest, WorkloadPattern,
};

use super::types::{
    AcceptanceThresholds, CandidateRun, CandidateScenario, Commission12StudyReport,
    HypotheticalSpendEnvelope, ProviderAttemptTrace,
};

#[derive(Clone, Copy)]
struct CandidateSpec {
    name: &'static str,
    strategy: ExecutionStrategy,
}

const CANDIDATES: [CandidateSpec; 5] = [
    CandidateSpec {
        name: "A_direct_execution",
        strategy: ExecutionStrategy::DirectExecution,
    },
    CandidateSpec {
        name: "B_joyride_only",
        strategy: ExecutionStrategy::JoyRideOnly,
    },
    CandidateSpec {
        name: "C_single_flight_only",
        strategy: ExecutionStrategy::SingleFlightOnly,
    },
    CandidateSpec {
        name: "D_joyride_plus_single_flight",
        strategy: ExecutionStrategy::JoyRideSingleFlightOnly,
    },
    CandidateSpec {
        name: "E_full_galx_reference",
        strategy: ExecutionStrategy::FullGalx,
    },
];

struct ScenarioSpec {
    name: &'static str,
    pattern: WorkloadPattern,
    tenants: usize,
    write_heavy: bool,
}

pub fn run_commission12_study(seed: u64, request_count: usize) -> Commission12StudyReport {
    run_commission12_study_with_profile(seed, request_count, Commission12Profile::default())
        .expect("built-in Commission 12 profile is valid")
}

pub fn run_commission12_study_with_profile(
    seed: u64,
    request_count: usize,
    profile: Commission12Profile,
) -> Result<Commission12StudyReport, String> {
    run_commission12_study_with_replay(seed, request_count, profile, Vec::new())
}

pub fn run_commission12_study_with_replay(
    seed: u64,
    request_count: usize,
    profile: Commission12Profile,
    normalized_replay: Vec<NormalizedReplayRecord>,
) -> Result<Commission12StudyReport, String> {
    profile.validate()?;
    validate_replay(&normalized_replay)?;
    let normalized_replay = sanitize_replay_records(normalized_replay);
    validate_replay(&normalized_replay)?;
    Ok(run_commission12_study_using_profile(
        seed,
        request_count.clamp(1, 10_000),
        profile,
        normalized_replay,
    ))
}

fn run_commission12_study_using_profile(
    seed: u64,
    request_count: usize,
    profile: Commission12Profile,
    normalized_replay: Vec<NormalizedReplayRecord>,
) -> Commission12StudyReport {
    let thresholds = AcceptanceThresholds::default();
    let mut scenarios = scenario_specs();
    if !normalized_replay.is_empty() {
        scenarios.push(ScenarioSpec {
            name: "normalized_replay",
            pattern: WorkloadPattern::Mixed,
            tenants: 1,
            write_heavy: false,
        });
    }
    let cost_model = SyntheticCostModel::default();
    let mut scenario_results = Vec::new();
    let mut provider_execution_trace = Vec::new();
    let mut representative_replay_schema = Vec::new();

    for (scenario_index, spec) in scenarios.iter().enumerate() {
        let mut requests = if spec.name == "normalized_replay" {
            normalized_replay
                .iter()
                .map(from_normalized_record)
                .collect()
        } else {
            WorkloadGenerator::generate(
                spec.pattern,
                request_count,
                seed + scenario_index as u64,
                spec.tenants,
            )
        };
        if spec.write_heavy {
            for (index, request) in requests.iter_mut().enumerate() {
                request.is_side_effecting = index % 5 != 0;
            }
        }
        if spec.name == "high_churn" {
            for (index, request) in requests.iter_mut().enumerate() {
                request.execution_identity = format!("churn_{index:08}");
            }
        }
        if spec.name == "mixed_production_like" {
            let profile = crate::domain::production_infrastructure::SyntheticWorkloadPopulation {
                name: "mixed_production_like".into(),
                key_reuse: 0.56,
                arrival_interval_multiplier: 0.75,
                concurrency_multiplier: 1.7,
                payload_multiplier: 1.6,
                tenant_concentration: 0.65,
                read_write_ratio: 0.82,
                provider_cost_multiplier: 1.0,
                failure_retry_rate: 0.0,
                transition_fraction: 0.20,
            };
            requests =
                materialize_population(&profile, request_count, seed + scenario_index as u64);
        }
        if spec.name == "normalized_replay" {
            representative_replay_schema = normalized_replay.iter().take(10).cloned().collect();
        }
        let token_overrides: BTreeMap<_, _> = if spec.name == "normalized_replay" {
            normalized_replay
                .iter()
                .map(|record| {
                    (
                        record.request_id.clone(),
                        (record.input_tokens, record.output_tokens),
                    )
                })
                .collect()
        } else {
            BTreeMap::new()
        };
        requests.sort_by_key(|request| (request.arrival_tick, request.request_id.clone()));
        let scenario_request_count = requests.len();
        if spec.name == "mixed_production_like" {
            representative_replay_schema =
                requests.iter().take(10).map(normalized_record).collect();
        }
        let (selective_strategy, selective_bypass, selection_reason) =
            selective_decision(&requests, spec.name);
        let mut pending_runs = Vec::new();
        for candidate in CANDIDATES {
            let (report, _, provider_metrics, trace) = run_candidate(
                spec.name,
                candidate.strategy,
                candidate.name,
                &requests,
                &token_overrides,
                &profile,
                &cost_model,
                seed + scenario_index as u64,
            );
            provider_execution_trace.extend(trace);
            pending_runs.push((candidate.name.to_string(), report, provider_metrics, 0usize));
        }
        let (selective_report, _, selective_provider, selective_trace) = run_candidate(
            spec.name,
            selective_strategy,
            "F_workload_aware_selective_galx",
            &requests,
            &token_overrides,
            &profile,
            &cost_model,
            seed + scenario_index as u64,
        );
        provider_execution_trace.extend(selective_trace);
        pending_runs.push((
            "F_workload_aware_selective_galx".into(),
            selective_report,
            selective_provider,
            selective_bypass,
        ));

        let direct_index = pending_runs
            .iter()
            .position(|(name, _, _, _)| name == "A_direct_execution")
            .expect("direct candidate always exists");
        let direct_cost = candidate_cost(
            &pending_runs[direct_index].1,
            &pending_runs[direct_index].2,
            None,
            &profile,
        );
        let pair_incremental_savings = pending_runs
            .iter()
            .find(|(name, _, _, _)| name == "D_joyride_plus_single_flight")
            .map(|(_, report, provider, _)| {
                candidate_cost(report, provider, Some(&direct_cost), &profile)
                    .net_savings_vs_direct_usd
            })
            .unwrap_or(0.0);
        let direct_report = pending_runs[direct_index].1.clone();
        let direct_provider = pending_runs[direct_index].2.clone();
        let direct_p95 = estimated_p95(&direct_report, &direct_provider);
        let mut runs = Vec::new();
        for (name, report, provider, forced_bypass) in pending_runs {
            let economics = if name == "A_direct_execution" {
                direct_cost.clone()
            } else {
                candidate_cost(&report, &provider, Some(&direct_cost), &profile)
            };
            let initial_calls = provider.logical_provider_requests;
            let safe_hits = report
                .causal_trace
                .iter()
                .filter(|event| event.operation == CausalOperation::CacheHit)
                .count() as u64;
            let unsafe_rejections = if report.strategy == ExecutionStrategy::DirectExecution {
                0
            } else {
                requests
                    .iter()
                    .filter(|request| request.is_side_effecting)
                    .count() as u64
            };
            let retry_amplification = if initial_calls == 0 {
                0.0
            } else {
                provider.retries as f64 / initial_calls as f64 * 100.0
            };
            let p50 = estimated_p50(&report, &provider);
            let p95 = estimated_p95(&report, &provider);
            let p99 = estimated_p99(&report, &provider);
            let cpu_us_per_request = if report.strategy == ExecutionStrategy::DirectExecution {
                0
            } else {
                (profile.galx_cpu_seconds_per_request * 1_000_000.0).round() as u64
            };
            let meets_latency = p95 as f64
                <= direct_p95 as f64
                    * (1.0 + thresholds.maximum_p95_latency_regression_percent / 100.0);
            let meets_retry = retry_amplification <= thresholds.maximum_retry_amplification_percent;
            let meets_memory = report.resources.peak_memory_bytes
                <= thresholds.maximum_galx_memory_bytes_per_worker;
            let meets_cpu =
                cpu_us_per_request <= thresholds.maximum_galx_cpu_microseconds_per_request;
            let meets_savings = economics.net_savings_vs_direct_usd
                >= thresholds.minimum_net_savings_usd_per_million_requests;
            let optional_increment = if name == "E_full_galx_reference" {
                economics.net_savings_vs_direct_usd - pair_incremental_savings
            } else {
                0.0
            };
            let meets_optional_gate = name != "E_full_galx_reference"
                || (optional_increment
                    >= thresholds.minimum_optional_mechanism_incremental_savings_usd_per_month
                    && !thresholds.optional_mechanisms_require_production_durability);
            let avoided = direct_provider
                .attempts_started
                .saturating_sub(provider.attempts_started);
            let monthly_scale =
                profile.reference_monthly_requests as f64 / scenario_request_count.max(1) as f64;
            let duplicate_requests_prevented =
                report.operations.single_flight_duplicate_leaders_avoided;
            let direct_bypass_requests = if name == "F_workload_aware_selective_galx" {
                forced_bypass
            } else {
                0
            };
            runs.push(CandidateRun {
                workload: spec.name.into(),
                configuration: name,
                request_count: scenario_request_count,
                direct_bypass_requests,
                initial_provider_requests: initial_calls,
                provider_requests_started: provider.attempts_started,
                provider_requests_avoided: avoided,
                duplicate_requests_prevented,
                provider_queue_time_avoided_ms_vs_direct: signed_delta(
                    direct_provider.queue_wait_total_ms,
                    provider.queue_wait_total_ms,
                ),
                provider_execution_time_avoided_ms_vs_direct: signed_delta(
                    direct_provider.execution_time_total_ms,
                    provider.execution_time_total_ms,
                ),
                retry_cost_prevented_usd_vs_direct: (direct_provider.retry_cost_usd
                    - provider.retry_cost_usd)
                    * monthly_scale,
                optional_mechanism_incremental_net_savings_usd: optional_increment,
                estimated_end_to_end_p50_ms: p50,
                estimated_end_to_end_p95_ms: p95,
                estimated_end_to_end_p99_ms: p99,
                peak_memory_bytes: report.resources.peak_memory_bytes,
                galx_cpu_units: report.resources.synthetic_cpu_units,
                retry_amplification_percent: retry_amplification,
                meets_latency_threshold: meets_latency,
                meets_retry_threshold: meets_retry,
                meets_memory_threshold: meets_memory,
                meets_cpu_threshold: meets_cpu,
                meets_net_savings_threshold: meets_savings,
                meets_optional_mechanism_gate: meets_optional_gate,
                provider,
                economics,
                cache_safe_reuse_count: safe_hits,
                unsafe_reuse_rejections: unsafe_rejections,
                source_report: format!(
                    "discrete_event_simulation:{}; provider_queue_model; normalized_synthetic_requests",
                    report.scenario_name
                ),
            });
        }
        let selected = runs
            .iter()
            .filter(|run| {
                run.meets_latency_threshold
                    && run.meets_retry_threshold
                    && run.meets_memory_threshold
                    && run.meets_cpu_threshold
                    && run.meets_net_savings_threshold
                    && run.meets_optional_mechanism_gate
            })
            .min_by(|left, right| {
                left.economics
                    .total_usd
                    .total_cmp(&right.economics.total_usd)
                    .then_with(|| {
                        candidate_complexity(&left.configuration)
                            .cmp(&candidate_complexity(&right.configuration))
                    })
            })
            .unwrap_or_else(|| {
                runs.iter()
                    .find(|run| run.configuration.starts_with("A_"))
                    .unwrap()
            });
        let minimum_economic = runs
            .iter()
            .min_by(|left, right| {
                left.economics
                    .total_usd
                    .total_cmp(&right.economics.total_usd)
            })
            .unwrap();
        scenario_results.push(CandidateScenario {
            name: spec.name.into(),
            request_count: scenario_request_count,
            direct_remains_best: selected.configuration.starts_with("A_"),
            selected_configuration: selected.configuration.clone(),
            selection_reason: if selected.configuration.starts_with("A_") {
                format!("Direct execution wins after overhead or no GALX candidate passes the predeclared gates. Selective policy: {selection_reason}")
            } else {
                format!("Lowest modeled monthly cost among candidates passing the predeclared gates. Selective policy: {selection_reason}")
            },
            minimum_economic_configuration: minimum_economic.configuration.clone(),
            runs,
        });
    }

    let max_addressable = 50_000.0 * 0.45;
    Commission12StudyReport {
        commission: "The Zenith Commission 12".into(),
        seed,
        request_count,
        profile,
        thresholds,
        scenarios: scenario_results,
        representative_replay_schema,
        provider_execution_trace,
        hypothetical_spend_envelope: HypotheticalSpendEnvelope {
            total_usd: 100_000.0,
            database_usd: 50_000.0,
            other_usd: 50_000.0,
            maximum_hypothesized_database_coverage_usd: max_addressable,
            unresolved_waste_low_usd: 4_000.0,
            unresolved_waste_high_usd: 7_500.0,
            realized_savings_claimed_usd: 0.0,
        },
        minimum_candidate: "JoyRide + Single-flight with explicit workload-aware direct bypass; BroccoliDB and CAS remain optional and are excluded from the minimum candidate.".into(),
        conclusions: vec![
            "JoyRide plus single-flight captures most duplicate execution reduction in repeatable, cache-safe workloads; direct execution is preferred for cold, high-churn, and side-effect-heavy classes when GALX overhead exceeds modeled marginal savings.".into(),
            "The provider queue model estimates queue wait and capacity relief in addition to request avoidance; it is a deterministic simulation, not provider telemetry.".into(),
            "Under published usage prices, provider token charges dominate these small examples. D1 operation savings become billable only beyond included row thresholds; operation counts are not interchangeable with bill reduction.".into(),
            "No $100,000 envelope savings are claimed. Its addressable and unresolved-waste quantities remain separate hypotheses.".into(),
            "Full GALX is a reference only. The predeclared $25 per modeled month incremental hurdle plus a durability gate keeps BroccoliDB/CAS out of the minimum candidate until their measured value and persistence semantics justify the complexity.".into(),
        ],
        validation_gaps: vec![
            "Provider capacity, account-specific rate limits, latency distributions, billing increments, and failure rates still require measured isolated-adapter telemetry.".into(),
            "The queue model uses seeded latency and failure distributions and does not call a live provider.".into(),
            "D1 rows-per-operation, monthly baseline usage, GALX fixed cost, CPU, memory, network price, and request volume are configurable assumptions; they are not account billing data.".into(),
            "No consented production trace was supplied. The bundled replay is synthetic and carries only normalized metadata.".into(),
            "Current BroccoliDB/CAS correctness exercises do not cross a durable production persistence boundary; neither is admitted to the minimum candidate.".into(),
            "Shadow observation cannot establish realized savings. A controlled opt-in canary with direct bypass and bill reconciliation remains a later gate.".into(),
        ],
        synthetic_only: true,
    }
}

fn scenario_specs() -> Vec<ScenarioSpec> {
    vec![
        ScenarioSpec {
            name: "highly_repetitive",
            pattern: WorkloadPattern::HighlyRepetitive,
            tenants: 1,
            write_heavy: false,
        },
        ScenarioSpec {
            name: "zipfian",
            pattern: WorkloadPattern::Zipfian,
            tenants: 3,
            write_heavy: false,
        },
        ScenarioSpec {
            name: "concurrent_duplicate_requests",
            pattern: WorkloadPattern::ConcurrentHotKeys,
            tenants: 2,
            write_heavy: false,
        },
        ScenarioSpec {
            name: "cold_unique",
            pattern: WorkloadPattern::UniformRandom,
            tenants: 1,
            write_heavy: false,
        },
        ScenarioSpec {
            name: "high_churn",
            pattern: WorkloadPattern::HighChurn,
            tenants: 2,
            write_heavy: false,
        },
        ScenarioSpec {
            name: "write_heavy_multi_tenant",
            pattern: WorkloadPattern::MultiTenant,
            tenants: 6,
            write_heavy: true,
        },
        ScenarioSpec {
            name: "large_payload",
            pattern: WorkloadPattern::LargePayload,
            tenants: 2,
            write_heavy: false,
        },
        ScenarioSpec {
            name: "mixed_production_like",
            pattern: WorkloadPattern::Mixed,
            tenants: 4,
            write_heavy: false,
        },
        ScenarioSpec {
            name: "burst_transition",
            pattern: WorkloadPattern::Bursty,
            tenants: 3,
            write_heavy: false,
        },
    ]
}

#[allow(clippy::too_many_arguments)]
fn run_candidate(
    scenario: &str,
    strategy: ExecutionStrategy,
    candidate_name: &str,
    requests: &[SyntheticRequest],
    token_overrides: &BTreeMap<String, (u64, u64)>,
    profile: &Commission12Profile,
    cost_model: &SyntheticCostModel,
    seed: u64,
) -> (
    SimulationReport,
    (),
    super::types::ProviderExecutionMetrics,
    Vec<ProviderAttemptTrace>,
) {
    let report = SimulationEngine::run_experiment_with_requests(
        &format!("commission12_{scenario}_{candidate_name}"),
        strategy,
        WorkloadPattern::Mixed,
        seed,
        requests.to_vec(),
        cost_model,
        ResourceLimits::default(),
        FaultInjectionConfig::default(),
        None,
        None,
    )
    .0;
    let request_map: BTreeMap<_, _> = requests
        .iter()
        .map(|request| (request.request_id.as_str(), request))
        .collect();
    let provider_requests: Vec<_> = report
        .causal_trace
        .iter()
        .filter(|event| event.operation == CausalOperation::ProviderAttempt)
        .filter_map(|event| {
            let request = request_map.get(event.request_id.as_str())?;
            Some(CandidateProviderRequest {
                request_id: event.request_id.clone(),
                tenant_pseudonym: pseudonym(&event.tenant_id),
                arrival_ms: event.tick.saturating_mul(10),
                input_tokens: token_overrides
                    .get(&event.request_id)
                    .map(|tokens| tokens.0)
                    .unwrap_or_else(|| {
                        profile
                            .request_input_tokens
                            .saturating_add((request.payload_bytes / 256) as u64)
                    }),
                output_tokens: token_overrides
                    .get(&event.request_id)
                    .map(|tokens| tokens.1)
                    .unwrap_or_else(|| {
                        profile
                            .request_output_tokens
                            .saturating_add(request.expected_tokens as u64)
                    }),
            })
        })
        .collect();
    let (provider, trace) = simulate_provider_execution(
        &provider_requests,
        &profile.provider_execution,
        profile.provider_price.input_usd_per_million_tokens,
        profile.provider_price.output_usd_per_million_tokens,
        seed,
    );
    (report, (), provider, trace)
}

fn selective_decision(
    requests: &[SyntheticRequest],
    workload: &str,
) -> (ExecutionStrategy, usize, String) {
    let mut safe_key_counts = BTreeMap::<(&str, &str), usize>::new();
    let mut safe_requests = 0usize;
    for request in requests.iter().filter(|request| !request.is_side_effecting) {
        safe_requests += 1;
        *safe_key_counts
            .entry((&request.tenant_id, &request.execution_identity))
            .or_default() += 1;
    }
    let repeated_safe = safe_key_counts
        .values()
        .map(|count| count.saturating_sub(1))
        .sum::<usize>();
    let reuse_share = repeated_safe as f64 / requests.len().max(1) as f64;
    let safe_share = safe_requests as f64 / requests.len().max(1) as f64;
    if reuse_share >= 0.05 && safe_share >= 0.20 {
        (
            ExecutionStrategy::JoyRideSingleFlightOnly,
            requests.iter().filter(|request| request.is_side_effecting).count(),
            format!("{workload}: safe repeated identity share {reuse_share:.3}, cache-safe share {safe_share:.3}; pair enabled"),
        )
    } else {
        (
            ExecutionStrategy::DirectExecution,
            requests.len(),
            format!("{workload}: safe repeated identity share {reuse_share:.3}, cache-safe share {safe_share:.3}; direct bypass"),
        )
    }
}

fn normalized_record(request: &SyntheticRequest) -> NormalizedReplayRecord {
    NormalizedReplayRecord {
        request_id: request.request_id.clone(),
        tenant_pseudonym: pseudonym(&request.tenant_id),
        identity_digest: format!(
            "id_{:016x}",
            stable_fingerprint(&request.execution_identity)
        ),
        arrival_ms: request.arrival_tick.saturating_mul(10),
        input_tokens: 900 + (request.payload_bytes / 256) as u64,
        output_tokens: 300 + request.expected_tokens as u64,
        payload_bytes: request.payload_bytes as u64,
        cache_safe: !request.is_side_effecting,
        side_effecting: request.is_side_effecting,
        freshness_class: "scenario_defined; production freshness must be explicit".into(),
        workload_label: "mixed_production_like_synthetic".into(),
    }
}

fn from_normalized_record(record: &NormalizedReplayRecord) -> SyntheticRequest {
    let freshness = record.freshness_class.to_ascii_lowercase();
    let bounded_freshness =
        freshness == "immutable" || freshness == "versioned" || freshness.starts_with("bounded_");
    let cache_safe = record.cache_safe && !record.side_effecting && bounded_freshness;
    SyntheticRequest {
        request_id: record.request_id.clone(),
        tenant_id: record.tenant_pseudonym.clone(),
        execution_identity: format!("{}:{}", record.identity_digest, record.freshness_class),
        arrival_tick: record.arrival_ms / 10,
        payload_bytes: record.payload_bytes.min(usize::MAX as u64) as usize,
        prompt: "Normalized privacy-preserving replay record".into(),
        expected_tokens: record.output_tokens.min(u32::MAX as u64) as u32,
        idempotency_key: None,
        workspace_id: "normalized_replay".into(),
        generation: 1,
        dependency_fingerprint: None,
        git_head: None,
        runtime_version: None,
        tool_version: None,
        is_side_effecting: !cache_safe,
        relevant_file_hashes: None,
    }
}

fn validate_replay(records: &[NormalizedReplayRecord]) -> Result<(), String> {
    if records.len() > 10_000 {
        return Err("normalized replay is limited to 10,000 records per offline run".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for record in records {
        if record.request_id.is_empty()
            || record.tenant_pseudonym.is_empty()
            || record.identity_digest.is_empty()
            || record.freshness_class.is_empty()
        {
            return Err(
                "normalized replay requires request, tenant, identity, and freshness pseudonyms"
                    .into(),
            );
        }
        if record.request_id.len() > 128
            || record.tenant_pseudonym.len() > 128
            || record.identity_digest.len() > 256
            || record.freshness_class.len() > 64
        {
            return Err("normalized replay identifiers exceed the bounded metadata schema".into());
        }
        if !seen.insert(record.request_id.as_str()) {
            return Err("normalized replay request_id values must be unique".into());
        }
        if record.input_tokens > 10_000_000
            || record.output_tokens > 10_000_000
            || record.payload_bytes > 1_073_741_824
        {
            return Err("normalized replay resource measurements exceed safety bounds".into());
        }
    }
    Ok(())
}

fn sanitize_replay_records(records: Vec<NormalizedReplayRecord>) -> Vec<NormalizedReplayRecord> {
    records
        .into_iter()
        .map(|mut record| {
            record.request_id = format!("req_{:016x}", stable_fingerprint(&record.request_id));
            record.tenant_pseudonym = pseudonym(&record.tenant_pseudonym);
            record.identity_digest =
                format!("id_{:016x}", stable_fingerprint(&record.identity_digest));
            let freshness = record.freshness_class.to_ascii_lowercase();
            let bounded = freshness.starts_with("bounded_")
                && freshness.len() <= 32
                && freshness
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
            record.freshness_class =
                if freshness == "immutable" || freshness == "versioned" || bounded {
                    freshness
                } else {
                    "unknown".into()
                };
            record.workload_label = "normalized_replay".into();
            record
        })
        .collect()
}

fn pseudonym(value: &str) -> String {
    format!("tenant_{:08x}", stable_fingerprint(value) as u32)
}

fn stable_fingerprint(value: &str) -> u64 {
    value.bytes().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ byte as u64).wrapping_mul(0x100000001b3)
    })
}

fn estimated_p50(
    report: &SimulationReport,
    provider: &super::types::ProviderExecutionMetrics,
) -> u64 {
    report.performance.p50_latency_ticks.saturating_mul(10) + provider.queue_wait_p50_ms
}
fn estimated_p95(
    report: &SimulationReport,
    provider: &super::types::ProviderExecutionMetrics,
) -> u64 {
    report.performance.p95_latency_ticks.saturating_mul(10) + provider.queue_wait_p95_ms
}
fn estimated_p99(
    report: &SimulationReport,
    provider: &super::types::ProviderExecutionMetrics,
) -> u64 {
    report.performance.p99_latency_ticks.saturating_mul(10) + provider.queue_wait_p99_ms
}
fn signed_delta(baseline: u64, candidate: u64) -> i64 {
    baseline as i64 - candidate as i64
}
fn candidate_complexity(name: &str) -> u8 {
    if name.starts_with("A_") {
        0
    } else if name.starts_with("B_") || name.starts_with("C_") {
        1
    } else if name.starts_with("D_") {
        2
    } else if name.starts_with("F_") {
        3
    } else {
        4
    }
}
