// [LAYER: DOMAIN]
//! Submodule 1 of `run` domain types (0% I/O).
#![allow(unused_imports)]

use crate::domain::pool::SelectionPolicy;
use crate::domain::shard::{Capability, ModelEvidence, ProviderKind};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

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
