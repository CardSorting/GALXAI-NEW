// [LAYER: DOMAIN]
//! Application and Tenant-Application installation health reports (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::isolation::boundaries::{
    ApplicationLifecycleStatus, ApplicationOwnerScope, ApplicationResourceBudget,
};
use crate::domain::isolation::faults::{CircuitStateView, FailureClassification, RecoveryStatus};
use crate::domain::isolation::lifecycle::{InstallationLifecycleState, InstallationResourceLimits};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplicationHealthReport {
    pub application_id: String,
    pub name: String,
    pub status: ApplicationLifecycleStatus,
    pub current_version: String,
    pub owner_scope: ApplicationOwnerScope,
    pub active_concurrent_runs: usize,
    pub total_installations: usize,
    pub active_installations: usize,
    pub quarantined_installations: usize,
    pub circuit: CircuitStateView,
    pub consecutive_failures: u32,
    pub total_failures: u64,
    pub daily_runs_used: u64,
    pub budget: ApplicationResourceBudget,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallationHealthReport {
    pub tenant_application_id: String,
    pub tenant_id: String,
    pub application_id: String,
    pub lifecycle_state: InstallationLifecycleState,
    pub installed_version: String,
    pub previous_version: Option<String>,
    pub generation_epoch: u64,
    pub active_concurrent_runs: usize,
    pub queue_depth: usize,
    pub daily_runs_used: u64,
    pub daily_tokens_used: u64,
    pub consecutive_failures: u32,
    pub total_failures: u64,
    pub recovery_attempts: u32,
    pub last_failure_classification: Option<FailureClassification>,
    pub last_failure_reason: Option<String>,
    pub recovery_status: RecoveryStatus,
    pub limits: InstallationResourceLimits,
    pub updated_at: DateTime<Utc>,
}
