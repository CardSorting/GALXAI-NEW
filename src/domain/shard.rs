// [LAYER: DOMAIN]
//! Shard Aggregate Root and associated Value Objects (`ProviderKind`, `Capability`,
//! `ModelEvidence`, `ShardAvailability`, `EncryptedCredential`, `FailureRecord`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

pub use crate::plumbing::crypto::EncryptedEnvelope as EncryptedCredential;

/// Maximum number of historical failure records retained per shard to prevent unbounded memory growth.
pub const MAX_SHARD_FAILURE_HISTORY: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    OpenAI,
    Anthropic,
    Google,
}

impl std::fmt::Display for ProviderKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProviderKind::OpenAI => write!(f, "openai"),
            ProviderKind::Anthropic => write!(f, "anthropic"),
            ProviderKind::Google => write!(f, "google"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Reasoning,
    LowLatency,
    ToolsAndCode,
    Streaming,
    Vision,
    LongContext,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelEvidence {
    pub model_id: String,
    pub capabilities: BTreeSet<Capability>,
    pub verified_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

impl ModelEvidence {
    pub fn is_fresh_at(&self, now: DateTime<Utc>) -> bool {
        match self.expires_at {
            Some(exp) => now < exp,
            None => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShardAvailability {
    Eligible,
    Cooldown,
    Revoked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailureRecord {
    pub timestamp: DateTime<Utc>,
    pub reason: String,
    pub was_rate_limit: bool,
}

/// Shard Aggregate Root representing a tenant-owned provider credential and its verified capability state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shard {
    pub shard_id: String,
    pub tenant_id: String,
    pub provider: ProviderKind,
    pub credential: EncryptedCredential,
    pub model_evidence: HashMap<String, ModelEvidence>,
    pub availability: ShardAvailability,
    pub cooldown_until: Option<DateTime<Utc>>,
    pub max_concurrency: usize,
    pub active_leases: BTreeSet<String>,
    pub failure_history: Vec<FailureRecord>,
    pub provider_config: HashMap<String, String>,
}

impl Shard {
    pub fn supports(&self, model: &str, required_caps: &[Capability], now: DateTime<Utc>) -> bool {
        if let Some(evidence) = self.model_evidence.get(model) {
            if !evidence.is_fresh_at(now) {
                return false;
            }
            required_caps
                .iter()
                .all(|c| evidence.capabilities.contains(c))
        } else {
            false
        }
    }

    pub fn is_available_at(&self, now: DateTime<Utc>) -> bool {
        match self.availability {
            ShardAvailability::Revoked => false,
            ShardAvailability::Cooldown => match self.cooldown_until {
                Some(until) => now >= until,
                None => false,
            },
            ShardAvailability::Eligible => match self.cooldown_until {
                Some(until) => now >= until,
                None => true,
            },
        }
    }

    pub fn has_capacity(&self) -> bool {
        self.active_leases.len() < self.max_concurrency
    }

    /// Appends a failure record while enforcing `MAX_SHARD_FAILURE_HISTORY` bounded retention.
    pub fn record_failure(&mut self, record: FailureRecord) {
        if self.failure_history.len() >= MAX_SHARD_FAILURE_HISTORY {
            let drain_count = self.failure_history.len() + 1 - MAX_SHARD_FAILURE_HISTORY;
            self.failure_history.drain(0..drain_count);
        }
        self.failure_history.push(record);
    }
}
