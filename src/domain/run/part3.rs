// [LAYER: DOMAIN]
//! Submodule 3 of `run` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::pool::SelectionPolicy;
use crate::domain::run::part1::*;
use crate::domain::shard::{Capability, ModelEvidence, ProviderKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxDispatchEntry {
    pub entry_id: String,
    pub run_id: String,
    pub tenant_id: String,
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
    #[serde(default)]
    pub installation_epoch: Option<u64>,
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
