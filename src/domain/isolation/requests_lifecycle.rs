// [LAYER: DOMAIN]
//! Lifecycle transition DTOs for Tenant, Application, and Installation boundaries (0% I/O).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::domain::isolation::lifecycle::InstallationLifecycleAction;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitionInstallationRequest {
    #[serde(flatten)]
    pub action: InstallationLifecycleAction,
    #[serde(default)]
    pub config: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub allowed_pool_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitionBoundaryStatusRequest {
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
}
