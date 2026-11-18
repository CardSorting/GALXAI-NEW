// [LAYER: DOMAIN]
//! Tenant and Application boundary definitions, statuses, and resource budgets (0% I/O).

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::isolation::faults::SharedDependencyKind;
use crate::domain::quota::InferenceTierKind;
use crate::domain::shard::{Capability, ProviderKind};

pub const APP_ID_FEDERATED_INFERENCE: &str = "federated-inference";
pub const APP_ID_CMS_PRESS: &str = "heav3ns-press-cms";
pub const APP_ID_CMS_COMMERCE: &str = "cms-commerce-ops";
pub const APP_ID_CMS_CHAT: &str = "cms-live-chat";
pub const APP_ID_CMS_ANALYTICS: &str = "cms-analytics";
pub const APP_ID_CMS_EMAIL: &str = "cms-email";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TenantLifecycleStatus {
    #[default]
    Active,
    Restricted,
    Suspended,
    Quarantined,
    Terminated,
}

impl TenantLifecycleStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Restricted => "restricted",
            Self::Suspended => "suspended",
            Self::Quarantined => "quarantined",
            Self::Terminated => "terminated",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "active" => Some(Self::Active),
            "restricted" => Some(Self::Restricted),
            "suspended" => Some(Self::Suspended),
            "quarantined" => Some(Self::Quarantined),
            "terminated" => Some(Self::Terminated),
            _ => None,
        }
    }

    pub fn is_executable(self) -> bool {
        matches!(self, Self::Active | Self::Restricted)
    }

    pub fn is_suspended_or_worse(self) -> bool {
        matches!(self, Self::Suspended | Self::Quarantined | Self::Terminated)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenantResourceLimits {
    pub max_concurrent_runs: usize,
    pub max_queue_depth: usize,
    pub max_storage_bytes: u64,
    pub max_installations: usize,
}

impl TenantResourceLimits {
    pub fn for_tier(tier: InferenceTierKind) -> Self {
        match tier {
            InferenceTierKind::Free => Self {
                max_concurrent_runs: 4,
                max_queue_depth: 32,
                max_storage_bytes: 64 * 1024 * 1024,
                max_installations: 8,
            },
            InferenceTierKind::Standard => Self {
                max_concurrent_runs: 16,
                max_queue_depth: 256,
                max_storage_bytes: 512 * 1024 * 1024,
                max_installations: 32,
            },
            InferenceTierKind::Pro => Self {
                max_concurrent_runs: 64,
                max_queue_depth: 1024,
                max_storage_bytes: 2 * 1024 * 1024 * 1024,
                max_installations: 128,
            },
            InferenceTierKind::Enterprise => Self {
                max_concurrent_runs: 256,
                max_queue_depth: 4096,
                max_storage_bytes: 16 * 1024 * 1024 * 1024,
                max_installations: 1024,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ApplicationOwnerScope {
    Platform,
    TenantOwned { owner_tenant_id: String },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationLifecycleStatus {
    #[default]
    Active,
    Degraded,
    Suspended,
    Retired,
}

impl ApplicationLifecycleStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Degraded => "degraded",
            Self::Suspended => "suspended",
            Self::Retired => "retired",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "active" => Some(Self::Active),
            "degraded" => Some(Self::Degraded),
            "suspended" => Some(Self::Suspended),
            "retired" => Some(Self::Retired),
            _ => None,
        }
    }

    pub fn is_executable(self) -> bool {
        matches!(self, Self::Active | Self::Degraded)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplicationResourceBudget {
    pub max_global_concurrency: usize,
    pub max_per_installation_concurrency: usize,
    pub daily_run_budget: Option<u64>,
    pub daily_token_budget: Option<u64>,
    pub storage_bytes_limit: Option<u64>,
    pub execution_timeout_ms: u64,
    pub circuit_failure_threshold: u32,
    pub circuit_cooldown_secs: u64,
}

impl Default for ApplicationResourceBudget {
    fn default() -> Self {
        Self {
            max_global_concurrency: 128,
            max_per_installation_concurrency: 16,
            daily_run_budget: None,
            daily_token_budget: None,
            storage_bytes_limit: Some(1024 * 1024 * 1024),
            execution_timeout_ms: 120_000,
            circuit_failure_threshold: 10,
            circuit_cooldown_secs: 30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplicationDefinition {
    pub application_id: String,
    pub name: String,
    pub description: String,
    pub owner_scope: ApplicationOwnerScope,
    pub status: ApplicationLifecycleStatus,
    pub current_version: String,
    #[serde(default)]
    pub published_versions: Vec<String>,
    #[serde(default)]
    pub required_capabilities: BTreeSet<Capability>,
    #[serde(default)]
    pub allowed_providers: BTreeSet<ProviderKind>,
    #[serde(default)]
    pub dependencies: BTreeSet<SharedDependencyKind>,
    #[serde(default)]
    pub resource_budget: ApplicationResourceBudget,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Returns canonical platform applications registered at startup.
pub fn builtin_platform_applications(now: DateTime<Utc>) -> Vec<ApplicationDefinition> {
    let entries = [
        (
            APP_ID_FEDERATED_INFERENCE,
            "Federated Inference Runtime",
            "Durable multi-shard inference execution, JoyRide reuse, and SSE streaming.",
            [
                SharedDependencyKind::D1Ledger,
                SharedDependencyKind::R2ObjectStore,
                SharedDependencyKind::DispatchQueue,
                SharedDependencyKind::StreamHub,
                SharedDependencyKind::UpstreamProvider,
            ]
            .into_iter()
            .collect::<BTreeSet<_>>(),
        ),
        (
            APP_ID_CMS_PRESS,
            "HEAV3NS-PRESS CMS",
            "Multi-tenant application authoring, micro overlays, and edge publishing.",
            [
                SharedDependencyKind::R2ObjectStore,
                SharedDependencyKind::CoordinationDo,
            ]
            .into_iter()
            .collect(),
        ),
        (
            APP_ID_CMS_COMMERCE,
            "CMS Commerce & Enterprise Ops",
            "Customer/staff RBAC, catalog, carts, orders, fulfillment, and refunds.",
            [
                SharedDependencyKind::D1Ledger,
                SharedDependencyKind::R2ObjectStore,
                SharedDependencyKind::CoordinationDo,
                SharedDependencyKind::EmailService,
            ]
            .into_iter()
            .collect(),
        ),
        (
            APP_ID_CMS_CHAT,
            "CMS Live Messenger",
            "Real-time visitor support inbox, SSE chat, and AI reply assistant.",
            [
                SharedDependencyKind::R2ObjectStore,
                SharedDependencyKind::CoordinationDo,
                SharedDependencyKind::StreamHub,
                SharedDependencyKind::UpstreamProvider,
            ]
            .into_iter()
            .collect(),
        ),
        (
            APP_ID_CMS_ANALYTICS,
            "CMS Link-in-Bio & Analytics",
            "Zero-maintenance visit counters, QR/NFC attribution, and click redirects.",
            [
                SharedDependencyKind::R2ObjectStore,
                SharedDependencyKind::CoordinationDo,
            ]
            .into_iter()
            .collect(),
        ),
        (
            APP_ID_CMS_EMAIL,
            "CMS Transactional & Inbound Email",
            "Order lifecycle email notifications and inbound support ticket routing.",
            [
                SharedDependencyKind::D1Ledger,
                SharedDependencyKind::R2ObjectStore,
                SharedDependencyKind::EmailService,
            ]
            .into_iter()
            .collect(),
        ),
    ];

    entries
        .into_iter()
        .map(|(id, name, desc, deps)| ApplicationDefinition {
            application_id: id.to_string(),
            name: name.to_string(),
            description: desc.to_string(),
            owner_scope: ApplicationOwnerScope::Platform,
            status: ApplicationLifecycleStatus::Active,
            current_version: "1.0.0".to_string(),
            published_versions: vec!["1.0.0".to_string()],
            required_capabilities: BTreeSet::new(),
            allowed_providers: BTreeSet::new(),
            dependencies: deps,
            resource_budget: ApplicationResourceBudget::default(),
            created_at: now,
            updated_at: now,
        })
        .collect()
}
