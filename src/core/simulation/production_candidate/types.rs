// [LAYER: CORE]
use serde::{Deserialize, Serialize};

use crate::domain::commission12::{Commission12Profile, NormalizedReplayRecord};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderAttemptTrace {
    pub request_id: String,
    pub tenant_pseudonym: String,
    pub attempt: u8,
    pub scheduled_ms: u64,
    pub started_ms: Option<u64>,
    pub finished_ms: u64,
    pub queue_wait_ms: u64,
    pub service_ms: u64,
    pub outcome: String,
    pub input_tokens_charged: u64,
    pub output_tokens_charged: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProviderExecutionMetrics {
    pub logical_provider_requests: u64,
    pub attempts_started: u64,
    pub successful_requests: u64,
    pub failed_requests: u64,
    pub retries: u64,
    pub throttles: u64,
    pub timeouts: u64,
    pub partial_failures: u64,
    pub queue_cancellations: u64,
    pub abandoned_provider_completions: u64,
    pub queue_wait_total_ms: u64,
    pub execution_time_total_ms: u64,
    pub queue_wait_p50_ms: u64,
    pub queue_wait_p95_ms: u64,
    pub queue_wait_p99_ms: u64,
    pub latency_p50_ms: u64,
    pub latency_p95_ms: u64,
    pub latency_p99_ms: u64,
    pub throughput_requests_per_second: f64,
    pub charged_input_tokens: u64,
    pub charged_output_tokens: u64,
    pub provider_cost_usd: f64,
    pub retry_cost_usd: f64,
    pub peak_in_flight: usize,
    pub peak_waiting: usize,
    pub requests_by_tenant_pseudonym: std::collections::BTreeMap<String, u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateCostBreakdown {
    pub provider_cost_usd: f64,
    pub d1_read_cost_usd: f64,
    pub d1_write_cost_usd: f64,
    pub d1_storage_cost_usd: f64,
    pub r2_operations_and_storage_cost_usd: f64,
    pub network_cost_usd: f64,
    pub galx_compute_memory_coordination_usd: f64,
    pub galx_fixed_cost_usd: f64,
    pub total_usd: f64,
    pub gross_savings_vs_direct_usd: f64,
    pub net_savings_vs_direct_usd: f64,
    pub d1_rows_read: u64,
    pub d1_rows_written: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateRun {
    pub workload: String,
    pub configuration: String,
    pub request_count: usize,
    pub direct_bypass_requests: usize,
    pub initial_provider_requests: u64,
    pub provider_requests_started: u64,
    pub provider_requests_avoided: u64,
    pub duplicate_requests_prevented: u64,
    pub provider_queue_time_avoided_ms_vs_direct: i64,
    pub provider_execution_time_avoided_ms_vs_direct: i64,
    pub retry_cost_prevented_usd_vs_direct: f64,
    pub optional_mechanism_incremental_net_savings_usd: f64,
    pub estimated_end_to_end_p50_ms: u64,
    pub estimated_end_to_end_p95_ms: u64,
    pub estimated_end_to_end_p99_ms: u64,
    pub peak_memory_bytes: u64,
    pub galx_cpu_units: u64,
    pub retry_amplification_percent: f64,
    pub meets_latency_threshold: bool,
    pub meets_retry_threshold: bool,
    pub meets_memory_threshold: bool,
    pub meets_cpu_threshold: bool,
    pub meets_net_savings_threshold: bool,
    pub meets_optional_mechanism_gate: bool,
    pub provider: ProviderExecutionMetrics,
    pub economics: CandidateCostBreakdown,
    pub cache_safe_reuse_count: u64,
    pub unsafe_reuse_rejections: u64,
    pub source_report: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateScenario {
    pub name: String,
    pub request_count: usize,
    pub runs: Vec<CandidateRun>,
    pub selected_configuration: String,
    pub selection_reason: String,
    pub minimum_economic_configuration: String,
    pub direct_remains_best: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcceptanceThresholds {
    pub maximum_p95_latency_regression_percent: f64,
    pub maximum_retry_amplification_percent: f64,
    pub maximum_galx_memory_bytes_per_worker: u64,
    pub maximum_galx_cpu_microseconds_per_request: u64,
    pub minimum_net_savings_usd_per_million_requests: f64,
    pub minimum_optional_mechanism_incremental_savings_usd_per_month: f64,
    pub optional_mechanisms_require_production_durability: bool,
    pub established_before_results: bool,
}

impl Default for AcceptanceThresholds {
    fn default() -> Self {
        Self {
            maximum_p95_latency_regression_percent: 5.0,
            maximum_retry_amplification_percent: 5.0,
            maximum_galx_memory_bytes_per_worker: 64 * 1024 * 1024,
            maximum_galx_cpu_microseconds_per_request: 250,
            minimum_net_savings_usd_per_million_requests: 0.0,
            minimum_optional_mechanism_incremental_savings_usd_per_month: 25.0,
            optional_mechanisms_require_production_durability: true,
            established_before_results: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Commission12StudyReport {
    pub commission: String,
    pub seed: u64,
    pub request_count: usize,
    pub profile: Commission12Profile,
    pub thresholds: AcceptanceThresholds,
    pub scenarios: Vec<CandidateScenario>,
    pub representative_replay_schema: Vec<NormalizedReplayRecord>,
    pub provider_execution_trace: Vec<ProviderAttemptTrace>,
    pub hypothetical_spend_envelope: HypotheticalSpendEnvelope,
    pub minimum_candidate: String,
    pub conclusions: Vec<String>,
    pub validation_gaps: Vec<String>,
    pub synthetic_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HypotheticalSpendEnvelope {
    pub total_usd: f64,
    pub database_usd: f64,
    pub other_usd: f64,
    pub maximum_hypothesized_database_coverage_usd: f64,
    pub unresolved_waste_low_usd: f64,
    pub unresolved_waste_high_usd: f64,
    pub realized_savings_claimed_usd: f64,
}
