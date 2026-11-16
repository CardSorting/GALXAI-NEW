// [LAYER: DOMAIN]
// @sovereign-ignore SPI-203
//! ExecutionRun Aggregate Root, RunStatus state machine, UsageRecord, AttributionRecord,
//! NormalizedResult, ResultManifest, and request/response DTOs.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

use crate::domain::pool::SelectionPolicy;
use crate::domain::shard::{Capability, ModelEvidence, ProviderKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RunStatus {
    Created,
    Validating,
    Rejected,
    Routing,
    Reserved,
    Unavailable,
    Dispatched,
    Streaming,
    Finalizing,
    Succeeded,
    Delivered,
    Failed,
    Unknown,
    Reconciling,
}

impl RunStatus {
    pub fn can_transition_to(&self, next: RunStatus) -> bool {
        use RunStatus::*;
        matches!(
            (self, next),
            (Created, Validating)
                | (Created, Rejected)
                | (Created, Unavailable)
                | (Validating, Rejected)
                | (Validating, Routing)
                | (Routing, Reserved)
                | (Routing, Unavailable)
                | (Routing, Rejected)
                | (Reserved, Dispatched)
                | (Reserved, Unknown)
                | (Reserved, Failed)
                | (Dispatched, Streaming)
                | (Dispatched, Finalizing)
                | (Dispatched, Failed)
                | (Dispatched, Unknown)
                | (Streaming, Finalizing)
                | (Streaming, Failed)
                | (Streaming, Unknown)
                | (Finalizing, Succeeded)
                | (Finalizing, Failed)
                | (Finalizing, Unknown)
                | (Succeeded, Delivered)
                | (Unknown, Reconciling)
                | (Reconciling, Succeeded)
                | (Reconciling, Failed)
                | (Reconciling, Unknown)
        )
    }

    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            RunStatus::Rejected
                | RunStatus::Unavailable
                | RunStatus::Succeeded
                | RunStatus::Delivered
                | RunStatus::Failed
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageRecord {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributionRecord {
    pub attribution_id: String,
    pub tenant_id: String,
    pub run_id: String,
    pub pool_id: String,
    pub shard_id: String,
    pub provider: ProviderKind,
    pub model: String,
    pub usage: UsageRecord,
    pub recorded_at: DateTime<Utc>,
}

/// Cumulative Infrastructure Efficiency & Economic Attribution metrics.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InfrastructureEfficiencyMetrics {
    pub operations_executed: u64,
    pub operations_avoided: u64,
    pub operations_deferred: u64,
    pub bytes_transferred_external: u64,
    pub bytes_served_from_memory: u64,
    pub bytes_avoided_through_reuse: u64,
    pub bytes_reduced_compression: u64,
    pub tokens_consumed: u64,
    pub tokens_saved: u64,
    pub tokens_estimated_saved: u64,
    pub estimated_cost_cents_avoided: f64,
    pub measured_latency_avoided_ms: u64,
    pub single_flight_coalesced: u64,
    #[serde(default)]
    pub single_flight_bypassed: u64,
    #[serde(default)]
    pub storage_operations_avoided: u64,
}

/// ExecutionRun Aggregate Root owning the lifecycle from admission through result delivery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionRun {
    pub run_id: String,
    pub tenant_id: String,
    pub idempotency_key: Option<String>,
    pub pool_id: Option<String>,
    pub shard_id: Option<String>,
    pub lease_id: Option<String>,
    pub provider: Option<ProviderKind>,
    #[serde(default)]
    pub requested_provider: Option<ProviderKind>,
    pub model: String,
    pub required_capabilities: Vec<Capability>,
    pub status: RunStatus,
    pub attempt_id: Option<String>,
    pub result_manifest_key: Option<String>,
    pub usage: Option<UsageRecord>,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxDispatchEntry {
    pub entry_id: String,
    pub run_id: String,
    pub tenant_id: String,
    pub created_at: DateTime<Utc>,
    pub dispatched: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShardRegistrationRequest {
    pub shard_id: String,
    pub provider: ProviderKind,
    pub api_key: String,
    #[serde(default = "default_max_concurrency")]
    pub max_concurrency: usize,
    #[serde(default)]
    pub model_evidence: Vec<ModelEvidence>,
    #[serde(default)]
    pub provider_config: HashMap<String, String>,
}

fn default_max_concurrency() -> usize {
    4
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolRegistrationRequest {
    pub pool_id: String,
    pub name: String,
    #[serde(default)]
    pub required_capabilities: BTreeSet<Capability>,
    #[serde(default)]
    pub supported_models: BTreeSet<String>,
    pub shard_ids: Vec<String>,
    #[serde(default = "default_selection_policy")]
    pub policy: SelectionPolicy,
    #[serde(default = "default_max_pool_concurrency")]
    pub max_pool_concurrency: usize,
}

fn default_selection_policy() -> SelectionPolicy {
    SelectionPolicy::LeastLoaded
}

fn default_max_pool_concurrency() -> usize {
    10
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunSubmissionRequest {
    pub model: String,
    #[serde(default)]
    pub provider: Option<ProviderKind>,
    #[serde(default)]
    pub pool_id: Option<String>,
    #[serde(default)]
    pub required_capabilities: Vec<Capability>,
    pub input: Vec<ChatMessage>,
    #[serde(default)]
    pub stream: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSubmissionResponse {
    pub run_id: String,
    pub status: String,
    pub run_status: RunStatus,
    pub status_url: String,
    pub events_url: String,
    pub result_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunEvent {
    pub id: u64,
    pub event: String,
    pub data: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedResult {
    pub run_id: String,
    pub tenant_id: String,
    pub provider: ProviderKind,
    pub model: String,
    pub shard_id: String,
    pub output_text: String,
    pub tool_calls: Vec<serde_json::Value>,
    pub usage: UsageRecord,
    pub completed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultManifest {
    pub run_id: String,
    pub tenant_id: String,
    pub provider: ProviderKind,
    pub model: String,
    pub input_key: String,
    pub input_checksum_sha256: String,
    pub event_segment_keys: Vec<String>,
    pub result_key: String,
    pub result_checksum_sha256: String,
    pub usage: UsageRecord,
    pub terminal_status: RunStatus,
    pub created_at: DateTime<Utc>,
}
