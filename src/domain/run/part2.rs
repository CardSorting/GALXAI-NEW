// [LAYER: DOMAIN]
//! Submodule 2 of `run` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::pool::SelectionPolicy;
use crate::domain::run::part1::*;
use crate::domain::shard::{Capability, ModelEvidence, ProviderKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributionRecord {
    pub attribution_id: String,
    pub tenant_id: String,
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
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
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
    #[serde(default)]
    pub installation_epoch: Option<u64>,
    pub idempotency_key: Option<String>,
    pub pool_id: Option<String>,
    #[serde(default)]
    pub requested_pool_id: Option<String>,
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
