// [LAYER: DOMAIN]
//! Submodule 5 of `run` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::pool::SelectionPolicy;
use crate::domain::run::part1::*;
use crate::domain::shard::{Capability, ModelEvidence, ProviderKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedResult {
    pub run_id: String,
    pub tenant_id: String,
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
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
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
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
