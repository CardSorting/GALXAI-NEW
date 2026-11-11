// [LAYER: CORE]
//! JoyRide Execution Cache types, budgets, scopes, fingerprints, and invalidation reasons.
//!
//! JoyRide is a bounded, high-throughput, in-process execution cache substrate for active hot paths.
//! It uses strict cache semantics: locality, bounded lifetime, explicit invalidation, pressure handling,
//! and secret-safe admission control.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const JOYRIDE_CACHE_KINDS: [JoyRideCacheKind; 5] = [
    JoyRideCacheKind::HotExecution,
    JoyRideCacheKind::TaskLocal,
    JoyRideCacheKind::WorkspaceIndex,
    JoyRideCacheKind::Verification,
    JoyRideCacheKind::ScratchArtifact,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JoyRideCacheKind {
    HotExecution,
    TaskLocal,
    WorkspaceIndex,
    Verification,
    ScratchArtifact,
}

impl JoyRideCacheKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            JoyRideCacheKind::HotExecution => "hotExecution",
            JoyRideCacheKind::TaskLocal => "taskLocal",
            JoyRideCacheKind::WorkspaceIndex => "workspaceIndex",
            JoyRideCacheKind::Verification => "verification",
            JoyRideCacheKind::ScratchArtifact => "scratchArtifact",
        }
    }

    pub fn eviction_rank(&self) -> u8 {
        match self {
            JoyRideCacheKind::HotExecution => 0,
            JoyRideCacheKind::ScratchArtifact => 1,
            JoyRideCacheKind::TaskLocal => 2,
            JoyRideCacheKind::Verification => 3,
            JoyRideCacheKind::WorkspaceIndex => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JoyRideDurability {
    MemoryOnly,
    Spillable,
    PersistedDiagnostic,
    PersistedReceipt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JoyRideSafetyClassification {
    Public,
    Workspace,
    TaskLocal,
    Sensitive,
    Unsafe,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JoyRideInvalidationReason {
    TtlExpired,
    TaskBoundaryChanged,
    TaskCompleted,
    TaskCancelled,
    TaskScopeChanged,
    WorkspaceClosed,
    WorkspaceDrift,
    WorkspaceGenerationChanged,
    WorkspaceFingerprintChanged,
    FileHashChanged,
    GitHeadChanged,
    DependencyFingerprintChanged,
    LockfileFingerprintChanged,
    CommandEnvironmentChanged,
    ApprovalBoundaryChanged,
    RuntimeVersionChanged,
    ToolVersionChanged,
    ConfigChanged,
    SecurityPolicyChanged,
    ManualFlush,
    ManualStaleMark,
    ValidationRequired,
    ValidationFailed,
    MemoryPressure,
    EmergencyPressure,
    EntryReplaced,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JoyRideScopeType {
    Task,
    Workspace,
    Verification,
    Scratch,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JoyRideCacheScope {
    pub scope_type: JoyRideScopeType,
    pub id: String,
}

impl JoyRideCacheScope {
    pub fn task(id: impl Into<String>) -> Self {
        Self {
            scope_type: JoyRideScopeType::Task,
            id: id.into(),
        }
    }

    pub fn workspace(id: impl Into<String>) -> Self {
        Self {
            scope_type: JoyRideScopeType::Workspace,
            id: id.into(),
        }
    }

    pub fn verification(id: impl Into<String>) -> Self {
        Self {
            scope_type: JoyRideScopeType::Verification,
            id: id.into(),
        }
    }

    pub fn scratch(id: impl Into<String>) -> Self {
        Self {
            scope_type: JoyRideScopeType::Scratch,
            id: id.into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoyRideValidationFingerprint {
    pub fingerprint: Option<String>,
    pub workspace_fingerprint: Option<String>,
    pub approval_boundary_id: Option<String>,
    pub generation: Option<u64>,
    pub dependency_fingerprint: Option<String>,
    pub lockfile_fingerprint: Option<String>,
    pub git_head: Option<String>,
    pub environment_fingerprint: Option<String>,
    pub runtime_version: Option<String>,
    pub tool_version: Option<String>,
    pub relevant_file_hashes: Option<BTreeMap<String, String>>,
}

pub type JoyRideCleanupHandler = Arc<dyn Fn(&JoyRideCacheEntry) + Send + Sync>;

#[derive(Clone)]
pub struct JoyRideSetMetadata {
    pub cache_kind: JoyRideCacheKind,
    pub scope: JoyRideCacheScope,
    pub owner_task_id: String,
    pub ttl_ms: u64,
    pub estimated_bytes: Option<usize>,
    pub fingerprint: String,
    pub workspace_fingerprint: String,
    pub approval_boundary_id: String,
    pub durability: JoyRideDurability,
    pub invalidation_reasons: Vec<JoyRideInvalidationReason>,
    pub cleanup_handler: Option<JoyRideCleanupHandler>,
    pub admission_reason: String,
    pub safety_classification: JoyRideSafetyClassification,
    pub generation: u64,
    pub dependency_fingerprint: Option<String>,
    pub lockfile_fingerprint: Option<String>,
    pub git_head: Option<String>,
    pub environment_fingerprint: Option<String>,
    pub runtime_version: Option<String>,
    pub tool_version: Option<String>,
    pub relevant_file_hashes: Option<BTreeMap<String, String>>,
}

#[derive(Clone)]
pub struct JoyRideCacheEntry {
    pub key: String,
    pub value: serde_json::Value,
    pub cache_kind: JoyRideCacheKind,
    pub scope: JoyRideCacheScope,
    pub owner_task_id: String,
    pub created_at_ms: u64,
    pub last_accessed_at_ms: u64,
    pub ttl_ms: u64,
    pub estimated_bytes: usize,
    pub fingerprint: String,
    pub workspace_fingerprint: String,
    pub approval_boundary_id: String,
    pub durability: JoyRideDurability,
    pub invalidation_reasons: Vec<JoyRideInvalidationReason>,
    pub cleanup_handler: Option<JoyRideCleanupHandler>,
    pub admission_reason: String,
    pub stale_reason: Option<JoyRideInvalidationReason>,
    pub access_count: u64,
    pub generation: u64,
    pub safety_classification: JoyRideSafetyClassification,
    pub dependency_fingerprint: Option<String>,
    pub lockfile_fingerprint: Option<String>,
    pub git_head: Option<String>,
    pub environment_fingerprint: Option<String>,
    pub runtime_version: Option<String>,
    pub tool_version: Option<String>,
    pub relevant_file_hashes: Option<BTreeMap<String, String>>,
    pub insertion_order: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JoyRideBudgetConfig {
    pub max_total_bytes: usize,
    pub max_entry_bytes: usize,
    pub max_per_task_bytes: usize,
    pub max_artifact_count: usize,
    pub max_artifact_bytes: usize,
    pub per_kind_budget_bytes: BTreeMap<JoyRideCacheKind, usize>,
    pub emergency_target_ratio: f64,
}

impl Default for JoyRideBudgetConfig {
    fn default() -> Self {
        const MIB: usize = 1024 * 1024;
        let mut per_kind = BTreeMap::new();
        per_kind.insert(JoyRideCacheKind::HotExecution, 4 * MIB);
        per_kind.insert(JoyRideCacheKind::TaskLocal, 8 * MIB);
        per_kind.insert(JoyRideCacheKind::WorkspaceIndex, 12 * MIB);
        per_kind.insert(JoyRideCacheKind::Verification, 8 * MIB);
        per_kind.insert(JoyRideCacheKind::ScratchArtifact, 8 * MIB);
        Self {
            max_total_bytes: 32 * MIB,
            max_entry_bytes: 512 * 1024,
            max_per_task_bytes: 8 * MIB,
            max_artifact_count: 128,
            max_artifact_bytes: MIB,
            per_kind_budget_bytes: per_kind,
            emergency_target_ratio: 0.35,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoyRideSetResult {
    pub accepted: bool,
    pub key: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoyRideTrimResult {
    pub trimmed_entries: usize,
    pub freed_bytes: usize,
    pub reason: JoyRideInvalidationReason,
}

#[derive(Default, Clone)]
pub struct JoyRideInvalidateTarget {
    pub scope: Option<JoyRideCacheScope>,
    pub cache_kind: Option<JoyRideCacheKind>,
    pub owner_task_id: Option<String>,
    pub workspace_fingerprint: Option<String>,
    pub approval_boundary_id: Option<String>,
    pub reason: Option<JoyRideInvalidationReason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoyRideEntrySummary {
    pub key: String,
    pub cache_kind: JoyRideCacheKind,
    pub estimated_bytes: usize,
    pub owner_task_id: String,
    pub access_count: u64,
    pub age_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JoyRideCacheStats {
    pub hit_count: u64,
    pub miss_count: u64,
    pub hit_rate: f64,
    pub miss_rate: f64,
    pub eviction_count: u64,
    pub stale_invalidation_count: u64,
    pub memory_usage_estimate: usize,
    pub per_cache_memory_estimate: BTreeMap<String, usize>,
    pub per_task_memory_estimate: BTreeMap<String, usize>,
    pub artifact_count: usize,
    pub verification_cache_reuse_count: u64,
    pub pressure_trim_events: u64,
    pub emergency_trim_events: u64,
    pub rejected_admission_count: u64,
    pub rejected_unsafe_entry_count: u64,
    pub rejected_oversized_entry_count: u64,
    pub average_entry_age_ms: f64,
    pub largest_entries: Vec<JoyRideEntrySummary>,
    pub hottest_keys: Vec<JoyRideEntrySummary>,
    pub stale_reuse_prevention_count: u64,
    pub task_cleanup_count: u64,
    pub scratch_cleanup_count: u64,
    pub spill_count: u64,
    pub cache_validation_failure_count: u64,
    pub duplicate_artifact_deduplication_count: u64,
    pub cross_tenant_access_denied_count: u64,
    pub expired_sweep_count: u64,
    pub entry_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JoyRideValidity {
    Missing,
    Valid,
    Stale,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoyRideExplainResult {
    pub exists: bool,
    pub key: String,
    pub cache_kind: Option<JoyRideCacheKind>,
    pub owner_task_id: Option<String>,
    pub scope: Option<JoyRideCacheScope>,
    pub admission_reason: Option<String>,
    pub validity: JoyRideValidity,
    pub stale_reason: Option<JoyRideInvalidationReason>,
    pub created_at_ms: Option<u64>,
    pub last_accessed_at_ms: Option<u64>,
    pub expires_at_ms: Option<u64>,
    pub ttl_ms: Option<u64>,
    pub age_ms: Option<u64>,
    pub estimated_bytes: Option<usize>,
    pub can_evict: bool,
    pub durability: Option<JoyRideDurability>,
    pub safety_classification: Option<JoyRideSafetyClassification>,
    pub invalidation_reasons: Vec<JoyRideInvalidationReason>,
    pub workspace_fingerprint: Option<String>,
    pub approval_boundary_id: Option<String>,
    pub generation: Option<u64>,
    pub fingerprint: Option<String>,
    pub access_count: Option<u64>,
}

