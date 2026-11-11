// [LAYER: CORE]
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderPoolProfile {
    pub name: String,
    pub max_concurrency: usize,
    pub requests_per_second: f64,
    pub burst_tokens: usize,
    pub base_service_ms: u64,
    pub latency_jitter_ms: u64,
    pub tokens_per_second: u64,
    pub provider_timeout_ms: u64,
    pub throttle_probability: f64,
    pub failure_probability: f64,
    pub outage_start_ms: Option<u64>,
    pub outage_end_ms: Option<u64>,
    pub max_retries: u8,
    pub retry_backoff_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapacityProfile {
    pub name: String,
    pub provider_pools: Vec<ProviderPoolProfile>,
    pub app_cpu_cores: f64,
    pub app_memory_mib: f64,
    pub database_connections: usize,
    pub database_ops_per_second: f64,
    pub network_mbps: f64,
    pub storage_ops_per_second: f64,
    pub request_deadline_ms: u64,
    pub cache_ttl_ms: u64,
    pub cache_lookup_cpu_ms: f64,
    pub cache_entry_kib: f64,
    pub baseline_cpu_ms_per_request: f64,
    pub database_ms_per_operation: f64,
    pub ingress_bytes_per_request: u64,
    pub egress_bytes_per_request: u64,
    pub provider_payload_bytes: u64,
    pub storage_ops_per_request: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapacityStudyConfig {
    pub profiles: Vec<CapacityProfile>,
    pub increasing_demand_rps: Vec<f64>,
    pub constant_competing_rps: f64,
    pub capacity_value_per_additional_request_usd: f64,
    pub monthly_provider_capacity_unit_cost_usd: f64,
    pub minimum_capacity_units: u64,
    pub scale_out_threshold_percent: f64,
    pub scale_cooldown_ms: u64,
    pub downscale_delay_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResourceCapacityLedger {
    pub resource: String,
    pub capacity_unit: String,
    pub provisioned_capacity: f64,
    pub useful_work_consumption: f64,
    pub redundant_work_consumption: f64,
    pub galx_overhead_consumption: f64,
    pub unused_headroom: f64,
    pub capacity_released_vs_direct: f64,
    pub additional_useful_work_consumption: f64,
    pub accounting_identity_error: f64,
    pub offered_demand: f64,
    pub utilization_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderPoolMetrics {
    pub provider_pool: String,
    pub initial_provider_requests: u64,
    pub provider_attempts_started: u64,
    pub provider_requests_succeeded: u64,
    pub provider_requests_failed: u64,
    pub provider_requests_cancelled: u64,
    pub retries: u64,
    pub throttles: u64,
    pub timeouts: u64,
    pub queue_wait_total_ms: u64,
    pub queue_wait_p50_ms: u64,
    pub queue_wait_p95_ms: u64,
    pub queue_wait_p99_ms: u64,
    pub service_time_total_ms: u64,
    pub request_latency_p50_ms: u64,
    pub request_latency_p95_ms: u64,
    pub request_latency_p99_ms: u64,
    pub peak_queue_depth: usize,
    pub peak_concurrency: usize,
    pub throughput_per_second: f64,
    pub fairness_jain_index: f64,
    pub starvation_events: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapacityRun {
    pub workload: String,
    pub profile: String,
    pub configuration: String,
    pub demand_mode: String,
    pub offered_target_rps: f64,
    pub target_requests: u64,
    pub competing_requests: u64,
    pub target_useful_completed: u64,
    pub competing_useful_completed: u64,
    pub total_useful_completed: u64,
    pub failed_or_deadline_requests: u64,
    pub useful_throughput_per_second: f64,
    pub estimated_max_sustainable_useful_rps: f64,
    pub limiting_resource: String,
    pub additional_competing_useful_requests_vs_direct: i64,
    pub maximum_request_latency_p50_ms: u64,
    pub maximum_request_latency_p95_ms: u64,
    pub maximum_request_latency_p99_ms: u64,
    pub peak_queue_depth: usize,
    pub cpu_queue_wait_total_ms: u64,
    pub database_queue_wait_total_ms: u64,
    pub network_queue_wait_total_ms: u64,
    pub provider_pools: Vec<ProviderPoolMetrics>,
    pub resources: Vec<ResourceCapacityLedger>,
    pub primary_bottleneck_before: String,
    pub primary_bottleneck_after: String,
    pub capacity_headroom_released: bool,
    pub additional_useful_work_observed: bool,
    pub saturation_gate_passed: bool,
    pub provider_savings_usd: f64,
    pub database_savings_usd: f64,
    pub capacity_value_usd: f64,
    pub deferred_expansion_value_usd: f64,
    pub galx_cost_usd: f64,
    pub net_direct_savings_usd: f64,
    pub modeled_total_value_usd: f64,
    pub value_counting_note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConstantDemandComparison {
    pub name: String,
    pub target_workload: String,
    pub competing_workload: String,
    pub capacity_profile: String,
    pub runs: Vec<CapacityRun>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaturationPoint {
    pub workload: String,
    pub capacity_profile: String,
    pub configuration: String,
    pub offered_target_rps: f64,
    pub offered_competing_rps: f64,
    pub target_useful_completed: u64,
    pub competing_useful_completed: u64,
    pub total_useful_completed: u64,
    pub useful_throughput_per_second: f64,
    pub request_latency_p95_ms: u64,
    pub error_rate_percent: f64,
    pub maximum_resource_utilization_percent: f64,
    pub estimated_max_sustainable_useful_rps: f64,
    pub limiting_resource: String,
    pub queue_depth_at_end: usize,
    pub saturation_boundary_crossed: bool,
    pub passes_predeclared_slo: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InfrastructureScalingResult {
    pub profile: String,
    pub configuration: String,
    pub scaling_policy: String,
    pub direct_capacity_units: u64,
    pub candidate_capacity_units: u64,
    pub direct_scale_events: u64,
    pub candidate_scale_events: u64,
    pub capacity_upgrade_deferred: bool,
    pub monthly_capacity_cost_direct_usd: f64,
    pub monthly_capacity_cost_candidate_usd: f64,
    pub immediate_savings_usd: f64,
    pub modeled_deferred_expansion_value_usd: f64,
    pub provisioned_invoice_unchanged: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Commission13StudyReport {
    pub commission: String,
    pub seed: u64,
    pub request_count: usize,
    pub observation_window_ms: u64,
    pub predeclared_latency_slo_p95_ms: u64,
    pub predeclared_error_rate_slo_percent: f64,
    pub predeclared_utilization_ceiling_percent: f64,
    pub study_configuration: CapacityStudyConfig,
    pub constant_demand: Vec<ConstantDemandComparison>,
    pub saturation_curves: Vec<SaturationPoint>,
    pub scaling_results: Vec<InfrastructureScalingResult>,
    pub capacity_multiplication_sensitivity: Vec<CapacityRun>,
    pub provider_execution_trace: Vec<super::provider_scheduler::ProviderAttemptEvent>,
    pub economic_envelope: HypotheticalCapacityEnvelope,
    pub findings: Vec<String>,
    pub gaps: Vec<String>,
    pub synthetic_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HypotheticalCapacityEnvelope {
    pub total_spend_usd: f64,
    pub database_spend_usd: f64,
    pub other_spend_usd: f64,
    pub max_database_coverage_usd: f64,
    pub unresolved_waste_low_usd: f64,
    pub unresolved_waste_high_usd: f64,
    pub realized_savings_usd: f64,
    pub capacity_value_is_separate: bool,
}
