// [LAYER: DOMAIN]
//! Tenant-Application installation aggregate and deterministic 12-stage lifecycle FSM (0% I/O).

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::errors::FabricError;
use crate::domain::isolation::faults::{FailureClassification, RecoveryStatus};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallationLifecycleState {
    #[default]
    Installed,
    Configured,
    Active,
    Degraded,
    Failed,
    Suspended,
    Quarantined,
    Recovering,
    Upgrading,
    Uninstalled,
}

impl InstallationLifecycleState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Installed => "installed",
            Self::Configured => "configured",
            Self::Active => "active",
            Self::Degraded => "degraded",
            Self::Failed => "failed",
            Self::Suspended => "suspended",
            Self::Quarantined => "quarantined",
            Self::Recovering => "recovering",
            Self::Upgrading => "upgrading",
            Self::Uninstalled => "uninstalled",
        }
    }

    pub fn is_executable(self) -> bool {
        matches!(self, Self::Active | Self::Degraded)
    }

    pub fn is_isolated_or_stopped(self) -> bool {
        matches!(
            self,
            Self::Suspended | Self::Quarantined | Self::Failed | Self::Uninstalled
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum InstallationLifecycleAction {
    Configure,
    Activate,
    Suspend,
    Quarantine {
        #[serde(default)]
        reason: Option<String>,
    },
    Restart,
    Recover,
    Upgrade {
        target_version: String,
    },
    Rollback,
    Uninstall,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallationResourceLimits {
    pub max_concurrency: usize,
    pub daily_run_limit: Option<u64>,
    pub daily_token_limit: Option<u64>,
    pub max_storage_bytes: u64,
    pub quarantine_failure_threshold: u32,
}

impl Default for InstallationResourceLimits {
    fn default() -> Self {
        Self {
            max_concurrency: 8,
            daily_run_limit: None,
            daily_token_limit: None,
            max_storage_bytes: 128 * 1024 * 1024,
            quarantine_failure_threshold: 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenantApplicationInstallation {
    pub tenant_application_id: String,
    pub tenant_id: String,
    pub application_id: String,
    #[serde(default)]
    pub linked_cms_app_id: Option<String>,
    pub lifecycle_state: InstallationLifecycleState,
    pub installed_version: String,
    #[serde(default)]
    pub previous_version: Option<String>,
    #[serde(default)]
    pub config: BTreeMap<String, String>,
    #[serde(default)]
    pub previous_config_snapshot: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub allowed_pool_ids: Vec<String>,
    #[serde(default)]
    pub resource_limits: InstallationResourceLimits,
    /// Monotonic epoch incremented on boundary fences (Suspend, Quarantine, Restart, Recover, Upgrade, Rollback, Uninstall).
    pub generation_epoch: u64,
    pub consecutive_failures: u32,
    pub total_failures: u64,
    pub recovery_attempts: u32,
    #[serde(default)]
    pub last_failure_classification: Option<FailureClassification>,
    #[serde(default)]
    pub last_failure_reason: Option<String>,
    pub recovery_status: RecoveryStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TenantApplicationInstallation {
    /// Applies a lifecycle action idempotently. Returns `Ok(true)` if state mutated,
    /// `Ok(false)` if the operation was an idempotent no-op.
    pub fn apply_action(
        &mut self,
        action: &InstallationLifecycleAction,
        new_config: Option<BTreeMap<String, String>>,
        allowed_pool_ids: Option<Vec<String>>,
        now: DateTime<Utc>,
    ) -> Result<bool, FabricError> {
        use InstallationLifecycleAction as Act;
        use InstallationLifecycleState as St;

        match action {
            Act::Configure => {
                if self.lifecycle_state == St::Uninstalled {
                    return Err(FabricError::Conflict(
                        "cannot configure an uninstalled tenant-application".to_string(),
                    ));
                }
                if let Some(cfg) = new_config {
                    self.previous_config_snapshot = Some(self.config.clone());
                    self.config = cfg;
                }
                if let Some(pools) = allowed_pool_ids {
                    self.allowed_pool_ids = pools;
                }
                if self.lifecycle_state == St::Installed {
                    self.lifecycle_state = St::Configured;
                }
                self.updated_at = now;
                Ok(true)
            }
            Act::Activate => match self.lifecycle_state {
                St::Active => Ok(false),
                St::Installed | St::Configured | St::Suspended | St::Recovering | St::Degraded => {
                    self.lifecycle_state = St::Active;
                    self.recovery_status = RecoveryStatus::Healthy;
                    self.updated_at = now;
                    Ok(true)
                }
                St::Quarantined | St::Failed => Err(FabricError::Conflict(format!(
                    "installation '{}' is in {:?}; execute recover or restart before activating",
                    self.tenant_application_id, self.lifecycle_state
                ))),
                St::Upgrading | St::Uninstalled => Err(FabricError::Conflict(format!(
                    "cannot activate installation '{}' from {:?}",
                    self.tenant_application_id, self.lifecycle_state
                ))),
            },
            Act::Suspend => match self.lifecycle_state {
                St::Suspended => Ok(false),
                St::Uninstalled => Err(FabricError::Conflict(
                    "cannot suspend an uninstalled tenant-application".to_string(),
                )),
                _ => {
                    self.lifecycle_state = St::Suspended;
                    self.generation_epoch = self.generation_epoch.saturating_add(1);
                    self.updated_at = now;
                    Ok(true)
                }
            },
            Act::Quarantine { reason } => match self.lifecycle_state {
                St::Quarantined => Ok(false),
                St::Uninstalled => Err(FabricError::Conflict(
                    "cannot quarantine an uninstalled tenant-application".to_string(),
                )),
                _ => {
                    self.lifecycle_state = St::Quarantined;
                    self.generation_epoch = self.generation_epoch.saturating_add(1);
                    self.recovery_status = RecoveryStatus::QuarantinedPendingOperator;
                    if let Some(msg) = reason.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                        self.last_failure_reason = Some(msg.to_string());
                    }
                    self.updated_at = now;
                    Ok(true)
                }
            },
            Act::Restart => {
                if self.lifecycle_state == St::Uninstalled {
                    return Err(FabricError::Conflict(
                        "cannot restart an uninstalled tenant-application".to_string(),
                    ));
                }
                self.lifecycle_state = St::Active;
                self.generation_epoch = self.generation_epoch.saturating_add(1);
                self.consecutive_failures = 0;
                self.recovery_attempts = self.recovery_attempts.saturating_add(1);
                self.recovery_status = RecoveryStatus::Recovered;
                self.updated_at = now;
                Ok(true)
            }
            Act::Recover => match self.lifecycle_state {
                St::Uninstalled => Err(FabricError::Conflict(
                    "cannot recover an uninstalled tenant-application".to_string(),
                )),
                St::Active
                    if self.consecutive_failures == 0
                        && self.recovery_status != RecoveryStatus::AwaitingReconciliation =>
                {
                    Ok(false)
                }
                _ => {
                    self.lifecycle_state = St::Active;
                    self.generation_epoch = self.generation_epoch.saturating_add(1);
                    self.consecutive_failures = 0;
                    self.recovery_attempts = self.recovery_attempts.saturating_add(1);
                    self.recovery_status = RecoveryStatus::Recovered;
                    self.updated_at = now;
                    Ok(true)
                }
            },
            Act::Upgrade { target_version } => {
                let ver = target_version.trim();
                if ver.is_empty() || ver.len() > 64 {
                    return Err(FabricError::BadRequest(
                        "target_version must be between 1 and 64 characters".to_string(),
                    ));
                }
                if matches!(self.lifecycle_state, St::Uninstalled | St::Quarantined) {
                    return Err(FabricError::Conflict(format!(
                        "cannot upgrade installation '{}' in state {:?}",
                        self.tenant_application_id, self.lifecycle_state
                    )));
                }
                if self.installed_version == ver {
                    return Ok(false);
                }
                self.previous_version = Some(self.installed_version.clone());
                self.previous_config_snapshot = Some(self.config.clone());
                self.installed_version = ver.to_string();
                if let Some(cfg) = new_config {
                    self.config = cfg;
                }
                self.lifecycle_state = St::Active;
                self.generation_epoch = self.generation_epoch.saturating_add(1);
                self.consecutive_failures = 0;
                self.recovery_status = RecoveryStatus::Healthy;
                self.updated_at = now;
                Ok(true)
            }
            Act::Rollback => {
                if self.lifecycle_state == St::Uninstalled {
                    return Err(FabricError::Conflict(
                        "cannot rollback an uninstalled tenant-application".to_string(),
                    ));
                }
                let Some(prev) = self.previous_version.take() else {
                    if self.recovery_status == RecoveryStatus::RolledBack {
                        return Ok(false);
                    }
                    return Err(FabricError::Conflict(
                        "no previous version recorded for rollback".to_string(),
                    ));
                };
                self.installed_version = prev;
                if let Some(prev_cfg) = self.previous_config_snapshot.take() {
                    self.config = prev_cfg;
                }
                if self.lifecycle_state != St::Suspended {
                    self.lifecycle_state = St::Active;
                }
                self.generation_epoch = self.generation_epoch.saturating_add(1);
                self.consecutive_failures = 0;
                self.recovery_attempts = self.recovery_attempts.saturating_add(1);
                self.recovery_status = RecoveryStatus::RolledBack;
                self.updated_at = now;
                Ok(true)
            }
            Act::Uninstall => {
                if self.lifecycle_state == St::Uninstalled {
                    return Ok(false);
                }
                self.lifecycle_state = St::Uninstalled;
                self.generation_epoch = self.generation_epoch.saturating_add(1);
                self.recovery_status = RecoveryStatus::Uninstalled;
                self.updated_at = now;
                Ok(true)
            }
        }
    }

    /// Records a runtime execution failure and auto-quarantines when threshold is reached.
    /// Returns `true` if this failure triggered automatic quarantine.
    pub fn record_failure(
        &mut self,
        classification: FailureClassification,
        reason: &str,
        now: DateTime<Utc>,
    ) -> bool {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        self.total_failures = self.total_failures.saturating_add(1);
        self.last_failure_classification = Some(classification);
        self.last_failure_reason = Some(reason.chars().take(240).collect());
        self.updated_at = now;

        let threshold = self.resource_limits.quarantine_failure_threshold.max(1);
        if self.lifecycle_state != InstallationLifecycleState::Uninstalled
            && self.lifecycle_state != InstallationLifecycleState::Suspended
            && self.consecutive_failures >= threshold
        {
            let was_quarantined = self.lifecycle_state == InstallationLifecycleState::Quarantined;
            self.lifecycle_state = InstallationLifecycleState::Quarantined;
            self.recovery_status = RecoveryStatus::QuarantinedPendingOperator;
            if !was_quarantined {
                self.generation_epoch = self.generation_epoch.saturating_add(1);
            }
            return !was_quarantined;
        }
        if self.lifecycle_state == InstallationLifecycleState::Active {
            self.lifecycle_state = InstallationLifecycleState::Degraded;
        }
        false
    }

    /// Clears transient failure counters on healthy execution completion.
    pub fn record_success(&mut self, now: DateTime<Utc>) {
        self.consecutive_failures = 0;
        if self.lifecycle_state == InstallationLifecycleState::Degraded {
            self.lifecycle_state = InstallationLifecycleState::Active;
        }
        if self.recovery_status == RecoveryStatus::QuarantinedPendingOperator {
            self.recovery_status = RecoveryStatus::Recovered;
        }
        self.updated_at = now;
    }
}
