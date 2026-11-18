// [LAYER: DOMAIN]
//! Boundary execution descriptors and tenant health telemetry (0% I/O).

use serde::{Deserialize, Serialize};

use crate::domain::isolation::boundaries::{TenantLifecycleStatus, TenantResourceLimits};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedExecutionBoundary {
    pub tenant_id: String,
    pub application_id: String,
    pub tenant_application_id: Option<String>,
    pub installation_epoch: Option<u64>,
    pub allowed_pool_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionAdmissionLease {
    pub lease_token: String,
    pub tenant_id: String,
    pub application_id: String,
    pub tenant_application_id: Option<String>,
    pub installation_epoch: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenantHealthReport {
    pub tenant_id: String,
    pub status: TenantLifecycleStatus,
    pub active_concurrent_runs: usize,
    pub active_installations: usize,
    pub quarantined_installations: usize,
    pub queue_depth: usize,
    pub storage_bytes_used: u64,
    pub limits: TenantResourceLimits,
    pub recent_isolation_violations: u64,
    pub recent_failures: u64,
}
