// [LAYER: DOMAIN]
use serde::{Deserialize, Serialize};

/// Account-specific limits are fixtures until replaced with measured provider telemetry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderExecutionProfile {
    pub max_concurrency: usize,
    pub max_requests_per_minute: u64,
    pub median_service_latency_ms: u64,
    pub latency_jitter_ms: u64,
    pub provider_timeout_ms: u64,
    pub client_queue_timeout_ms: u64,
    pub tokens_per_second: u64,
    pub throttle_probability: f64,
    pub partial_failure_probability: f64,
    pub max_retries: u8,
    pub retry_backoff_ms: u64,
}
