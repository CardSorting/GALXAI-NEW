// [LAYER: DOMAIN]
//! WorkloadPool Aggregate Root, SelectionPolicy Value Object, and Lease Entity.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::domain::shard::{Capability, ProviderKind};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    pub lease_id: String,
    pub run_id: String,
    pub pool_id: String,
    pub shard_id: String,
    pub tenant_id: String,
    pub acquired_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectionPolicy {
    LeastLoaded,
    ProviderPreference(Vec<ProviderKind>),
    RoundRobin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkloadPool {
    pub pool_id: String,
    pub tenant_id: String,
    pub name: String,
    pub required_capabilities: BTreeSet<Capability>,
    pub supported_models: BTreeSet<String>,
    pub shard_ids: Vec<String>,
    pub policy: SelectionPolicy,
    pub max_pool_concurrency: usize,
}

impl WorkloadPool {
    pub fn accepts_model(&self, model: &str) -> bool {
        self.supported_models.is_empty() || self.supported_models.contains(model)
    }

    pub fn merged_required_capabilities(&self, request_caps: &[Capability]) -> Vec<Capability> {
        let mut all_caps: Vec<Capability> =
            self.required_capabilities.iter().copied().collect();
        for c in request_caps {
            if !all_caps.contains(c) {
                all_caps.push(*c);
            }
        }
        all_caps
    }
}

