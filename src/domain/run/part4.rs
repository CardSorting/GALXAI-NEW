// [LAYER: DOMAIN]
//! Submodule 4 of `run` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::pool::SelectionPolicy;
use crate::domain::run::part1::*;
use crate::domain::shard::{Capability, ModelEvidence, ProviderKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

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
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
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
