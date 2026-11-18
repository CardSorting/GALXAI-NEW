// [LAYER: DOMAIN]
//! Fault taxonomy, failure classifications, recovery statuses, and attribution records (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IsolationBoundaryKind {
    Tenant,
    Application,
    TenantApplication,
    SharedApplicationInfra,
    SharedPlatformInfra,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SharedDependencyKind {
    D1Ledger,
    R2ObjectStore,
    DispatchQueue,
    StreamHub,
    UpstreamProvider,
    CoordinationDo,
    EmailService,
}

impl SharedDependencyKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::D1Ledger => "d1_ledger",
            Self::R2ObjectStore => "r2_object_store",
            Self::DispatchQueue => "dispatch_queue",
            Self::StreamHub => "stream_hub",
            Self::UpstreamProvider => "upstream_provider",
            Self::CoordinationDo => "coordination_do",
            Self::EmailService => "email_service",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "d1" | "d1_ledger" | "ledger" => Some(Self::D1Ledger),
            "r2" | "r2_object_store" | "storage" => Some(Self::R2ObjectStore),
            "queue" | "dispatch_queue" => Some(Self::DispatchQueue),
            "stream" | "stream_hub" => Some(Self::StreamHub),
            "provider" | "upstream_provider" => Some(Self::UpstreamProvider),
            "coordination" | "coordination_do" => Some(Self::CoordinationDo),
            "email" | "email_service" => Some(Self::EmailService),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureClassification {
    #[default]
    None,
    TenantQuotaExceeded,
    TenantRestrictedOrSuspended,
    ApplicationUnavailable,
    ApplicationDefect,
    InstallationMisconfigured,
    InstallationSuspended,
    InstallationQuarantined,
    InstallationRuntimeFailure,
    UpstreamRateLimited,
    UpstreamTimeoutAmbiguous,
    UpstreamProviderError,
    SharedDependencyUnavailable,
    IsolationViolation,
    AuthorizationDenied,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryStatus {
    #[default]
    Healthy,
    AwaitingReconciliation,
    QuarantinedPendingOperator,
    Recovering,
    Recovered,
    RolledBack,
    Uninstalled,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum CircuitStateView {
    #[default]
    Closed,
    Open {
        until: DateTime<Utc>,
        reason: String,
    },
    HalfOpen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IsolationAttributionEvent {
    pub event_id: String,
    pub tenant_id: String,
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
    #[serde(default)]
    pub execution_id: Option<String>,
    #[serde(default)]
    pub job_id: Option<String>,
    pub boundary: IsolationBoundaryKind,
    pub classification: FailureClassification,
    pub recovery_status: RecoveryStatus,
    pub action: String,
    pub outcome: String,
    pub detail: String,
    pub created_at: DateTime<Utc>,
}
