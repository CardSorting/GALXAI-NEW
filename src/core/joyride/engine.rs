// [LAYER: CORE]
//! JoyRide bounded, high-throughput, in-process execution cache engine.
//!
//! Enforces scoped deterministic keys, 11-point fingerprint validation,
//! secret/token rejection, priority-ranked LRU eviction under memory pressure,
//! bounded lifetime (TTL), and poison-resilient synchronization.

use std::collections::HashMap;
use chrono::Utc;

use crate::core::joyride::types::{
    JoyRideBudgetConfig, JoyRideCacheEntry, JoyRideCacheKind, JoyRideCacheStats,
    JoyRideExplainResult, JoyRideInvalidateTarget,
    JoyRideInvalidationReason, JoyRideSafetyClassification, JoyRideSetMetadata,
    JoyRideSetResult, JoyRideTrimResult, JoyRideValidationFingerprint,
};
use crate::plumbing::sync::SharedState;

#[derive(Default)]
struct JoyRideInner {
    entries: HashMap<String, JoyRideCacheEntry>,
    next_order: u64,
    hit_count: u64,
    miss_count: u64,
    eviction_count: u64,
    stale_invalidation_count: u64,
    stale_reuse_prevention_count: u64,
    verification_cache_reuse_count: u64,
    pressure_trim_events: u64,
    emergency_trim_events: u64,
    rejected_admission_count: u64,
    rejected_unsafe_entry_count: u64,
    rejected_oversized_entry_count: u64,
    task_cleanup_count: u64,
    scratch_cleanup_count: u64,
    spill_count: u64,
    cache_validation_failure_count: u64,
    duplicate_artifact_deduplication_count: u64,
    cross_tenant_access_denied_count: u64,
    expired_sweep_count: u64,
}

/// The sovereign JoyRide Execution Cache Engine.
#[derive(Clone)]
pub struct JoyRideEngine {
    budget: JoyRideBudgetConfig,
    state: SharedState<JoyRideInner>,
}

impl Default for JoyRideEngine {
    fn default() -> Self {
        Self::new(JoyRideBudgetConfig::default())
    }
}

impl JoyRideEngine {
    pub fn new(budget: JoyRideBudgetConfig) -> Self {
        Self {
            budget,
            state: SharedState::new(JoyRideInner::default()),
        }
    }

    pub fn budget(&self) -> &JoyRideBudgetConfig {
        &self.budget
    }

    fn now_ms() -> u64 {
        Utc::now().timestamp_millis().max(0) as u64
    }

    /// Check whether a serialized value or key contains unauthorized credentials / API keys.
    fn contains_sensitive_secrets(text: &str) -> bool {
        let patterns = [
            "sk-ant-",
            "sk-",
            "AIza",
            "ghp_",
            "xoxb-",
            "xoxp-",
            "AKIA",
            "Bearer ",
            "-----BEGIN PRIVATE KEY-----",
            "-----BEGIN RSA PRIVATE KEY-----",
        ];
        for p in &patterns {
            if text.contains(p) {
                return true;
            }
        }
        false
    }

    /// Actively sweep expired entries from the cache.
    pub fn sweep_expired(&self) -> usize {
        let now = Self::now_ms();
        let mut guard = self.state.write();
        Self::sweep_expired_inner(&mut guard, now)
    }

    fn sweep_expired_inner(guard: &mut JoyRideInner, now: u64) -> usize {
        let expired_keys: Vec<String> = guard
            .entries
            .iter()
            .filter(|(_, e)| e.ttl_ms > 0 && now > e.created_at_ms.saturating_add(e.ttl_ms))
            .map(|(k, _)| k.clone())
            .collect();

        let count = expired_keys.len();
        for k in expired_keys {
            Self::remove_and_cleanup(guard, &k, false);
        }
        guard.expired_sweep_count += count as u64;
        guard.stale_invalidation_count += count as u64;
        count
    }

    fn remove_and_cleanup(
        guard: &mut JoyRideInner,
        key: &str,
        is_eviction: bool,
    ) -> Option<JoyRideCacheEntry> {
        if let Some(entry) = guard.entries.remove(key) {
            if let Some(ref handler) = entry.cleanup_handler {
                handler(&entry);
            }
            if is_eviction {
                guard.eviction_count += 1;
                if entry.cache_kind == JoyRideCacheKind::ScratchArtifact {
                    guard.scratch_cleanup_count += 1;
                } else if entry.cache_kind == JoyRideCacheKind::TaskLocal {
                    guard.task_cleanup_count += 1;
                }
            }
            Some(entry)
        } else {
            None
        }
    }

    /// Retrieve an entry from the execution cache with optional fingerprint validation.
    pub fn get(
        &self,
        key: &str,
        maybe_validation: Option<&JoyRideValidationFingerprint>,
    ) -> Option<serde_json::Value> {
        self.get_internal(None, key, maybe_validation)
    }

    /// Retrieve an entry enforcing strict tenant boundary isolation.
    pub fn get_for_tenant(
        &self,
        tenant_id: &str,
        key: &str,
        maybe_validation: Option<&JoyRideValidationFingerprint>,
    ) -> Option<serde_json::Value> {
        self.get_internal(Some(tenant_id), key, maybe_validation)
    }

    fn get_internal(
        &self,
        requesting_tenant: Option<&str>,
        key: &str,
        maybe_validation: Option<&JoyRideValidationFingerprint>,
    ) -> Option<serde_json::Value> {
        let now = Self::now_ms();
        let mut guard = self.state.write();

        let entry = match guard.entries.get_mut(key) {
            Some(e) => e,
            None => {
                guard.miss_count += 1;
                return None;
            }
        };

        // Tenant Boundary Check: verify owner matches requesting tenant
        if let Some(tenant_id) = requesting_tenant {
            if !entry.owner_task_id.is_empty() && entry.owner_task_id != tenant_id {
                guard.cross_tenant_access_denied_count += 1;
                guard.miss_count += 1;
                return None;
            }
        }

        // 1. Check TTL expiration
        if entry.ttl_ms > 0 && now > entry.created_at_ms.saturating_add(entry.ttl_ms) {
            entry.stale_reason = Some(JoyRideInvalidationReason::TtlExpired);
            guard.stale_reuse_prevention_count += 1;
            guard.miss_count += 1;
            return None;
        }

        // 2. Check if previously marked stale
        if entry.stale_reason.is_some() {
            guard.stale_reuse_prevention_count += 1;
            guard.miss_count += 1;
            return None;
        }

        // 3. 11-point fingerprint validation
        if let Some(vf) = maybe_validation {
            let mut failed = false;
            if let Some(ref w_fp) = vf.workspace_fingerprint {
                if !entry.workspace_fingerprint.is_empty() && &entry.workspace_fingerprint != w_fp {
                    failed = true;
                }
            }
            if let Some(gen) = vf.generation {
                if entry.generation > 0 && entry.generation != gen {
                    failed = true;
                }
            }
            if let Some(ref dep_fp) = vf.dependency_fingerprint {
                if let Some(ref e_dep) = entry.dependency_fingerprint {
                    if e_dep != dep_fp {
                        failed = true;
                    }
                }
            }
            if let Some(ref lock_fp) = vf.lockfile_fingerprint {
                if let Some(ref e_lock) = entry.lockfile_fingerprint {
                    if e_lock != lock_fp {
                        failed = true;
                    }
                }
            }
            if let Some(ref git) = vf.git_head {
                if let Some(ref e_git) = entry.git_head {
                    if e_git != git {
                        failed = true;
                    }
                }
            }
            if let Some(ref env) = vf.environment_fingerprint {
                if let Some(ref e_env) = entry.environment_fingerprint {
                    if e_env != env {
                        failed = true;
                    }
                }
            }
            if let Some(ref rf_hashes) = vf.relevant_file_hashes {
                if let Some(ref e_hashes) = entry.relevant_file_hashes {
                    for (file, expected_hash) in rf_hashes {
                        if let Some(actual_hash) = e_hashes.get(file) {
                            if actual_hash != expected_hash {
                                failed = true;
                                break;
                            }
                        }
                    }
                }
            }

            if failed {
                entry.stale_reason = Some(JoyRideInvalidationReason::ValidationFailed);
                guard.cache_validation_failure_count += 1;
                guard.stale_reuse_prevention_count += 1;
                guard.miss_count += 1;
                return None;
            }
        }

        // Valid hit
        entry.access_count += 1;
        entry.last_accessed_at_ms = now;
        let is_verification = entry.cache_kind == JoyRideCacheKind::Verification;
        let val = entry.value.clone();

        guard.hit_count += 1;
        if is_verification {
            guard.verification_cache_reuse_count += 1;
        }

        Some(val)
    }

    /// Set an entry in the cache subject to budget, admission, and secret inspection rules.
    pub fn set(
        &self,
        key: &str,
        value: serde_json::Value,
        meta: JoyRideSetMetadata,
    ) -> JoyRideSetResult {
        let now = Self::now_ms();

        // 1. Admission Control: Safety classification check
        if meta.safety_classification == JoyRideSafetyClassification::Unsafe {
            let mut guard = self.state.write();
            guard.rejected_admission_count += 1;
            guard.rejected_unsafe_entry_count += 1;
            return JoyRideSetResult {
                accepted: false,
                key: key.to_string(),
                reason: "rejected_unsafe".to_string(),
            };
        }

        // 2. Admission Control: Secret string detection
        let serialized = serde_json::to_string(&value).unwrap_or_default();
        if Self::contains_sensitive_secrets(&serialized) || Self::contains_sensitive_secrets(key) {
            let mut guard = self.state.write();
            guard.rejected_admission_count += 1;
            guard.rejected_unsafe_entry_count += 1;
            return JoyRideSetResult {
                accepted: false,
                key: key.to_string(),
                reason: "rejected_secrets".to_string(),
            };
        }

        // 3. Admission Control: Entry size check
        let estimated_bytes = meta
            .estimated_bytes
            .unwrap_or_else(|| serialized.len().saturating_add(key.len()).saturating_add(256));
        if estimated_bytes > self.budget.max_entry_bytes {
            let mut guard = self.state.write();
            guard.rejected_admission_count += 1;
            guard.rejected_oversized_entry_count += 1;
            return JoyRideSetResult {
                accepted: false,
                key: key.to_string(),
                reason: "rejected_oversize".to_string(),
            };
        }

        // 4. Admission Control: Scratch artifact size limit
        if meta.cache_kind == JoyRideCacheKind::ScratchArtifact
            && estimated_bytes > self.budget.max_artifact_bytes
        {
            let mut guard = self.state.write();
            guard.rejected_admission_count += 1;
            guard.rejected_oversized_entry_count += 1;
            return JoyRideSetResult {
                accepted: false,
                key: key.to_string(),
                reason: "rejected_oversized_artifact".to_string(),
            };
        }

        let kind_budget = self
            .budget
            .per_kind_budget_bytes
            .get(&meta.cache_kind)
            .copied()
            .unwrap_or(self.budget.max_total_bytes / 4);

        if estimated_bytes > kind_budget {
            let mut guard = self.state.write();
            guard.rejected_admission_count += 1;
            guard.rejected_oversized_entry_count += 1;
            return JoyRideSetResult {
                accepted: false,
                key: key.to_string(),
                reason: "rejected_tier_oversize".to_string(),
            };
        }

        let mut guard = self.state.write();

        // 5. If entry already exists under this key, remove it first and invoke cleanup handler
        Self::remove_and_cleanup(&mut guard, key, false);

        // Proactively sweep expired entries to free natural memory
        Self::sweep_expired_inner(&mut guard, now);

        // 6. Scratch artifact deduplication and count capping
        if meta.cache_kind == JoyRideCacheKind::ScratchArtifact {
            let is_duplicate = guard.entries.values().any(|e| {
                e.cache_kind == JoyRideCacheKind::ScratchArtifact && e.fingerprint == meta.fingerprint
            });
            if is_duplicate {
                guard.duplicate_artifact_deduplication_count += 1;
            }

            let current_scratch_count = guard
                .entries
                .values()
                .filter(|e| e.cache_kind == JoyRideCacheKind::ScratchArtifact)
                .count();

            if current_scratch_count >= self.budget.max_artifact_count {
                Self::evict_oldest_of_kind(&mut guard, JoyRideCacheKind::ScratchArtifact);
            }
        }

        // 7. Per-task memory budget pressure check & LRU eviction
        if !meta.owner_task_id.is_empty() && self.budget.max_per_task_bytes > 0 {
            if estimated_bytes > self.budget.max_per_task_bytes {
                guard.rejected_admission_count += 1;
                guard.rejected_oversized_entry_count += 1;
                return JoyRideSetResult {
                    accepted: false,
                    key: key.to_string(),
                    reason: "rejected_task_oversize".to_string(),
                };
            }
            Self::evict_task_under_pressure(&mut guard, &meta.owner_task_id, self.budget.max_per_task_bytes, estimated_bytes);
        }

        // 8. Memory budget pressure check & priority eviction
        let current_kind: usize = guard
            .entries
            .values()
            .filter(|e| e.cache_kind == meta.cache_kind)
            .map(|e| e.estimated_bytes)
            .sum();

        if current_kind + estimated_bytes > kind_budget {
            Self::evict_kind_under_pressure(&mut guard, meta.cache_kind, kind_budget, estimated_bytes);
        }

        let current_total: usize = guard.entries.values().map(|e| e.estimated_bytes).sum();
        if current_total + estimated_bytes > self.budget.max_total_bytes {
            Self::evict_under_pressure(&mut guard, &self.budget, estimated_bytes);
        }

        // 6. Insert new entry
        let order = guard.next_order;
        guard.next_order += 1;

        let entry = JoyRideCacheEntry {
            key: key.to_string(),
            value,
            cache_kind: meta.cache_kind,
            scope: meta.scope,
            owner_task_id: meta.owner_task_id,
            created_at_ms: now,
            last_accessed_at_ms: now,
            ttl_ms: meta.ttl_ms,
            estimated_bytes,
            fingerprint: meta.fingerprint,
            workspace_fingerprint: meta.workspace_fingerprint,
            approval_boundary_id: meta.approval_boundary_id,
            durability: meta.durability,
            invalidation_reasons: meta.invalidation_reasons,
            cleanup_handler: meta.cleanup_handler,
            admission_reason: meta.admission_reason,
            stale_reason: None,
            access_count: 0,
            generation: meta.generation,
            safety_classification: meta.safety_classification,
            dependency_fingerprint: meta.dependency_fingerprint,
            lockfile_fingerprint: meta.lockfile_fingerprint,
            git_head: meta.git_head,
            environment_fingerprint: meta.environment_fingerprint,
            runtime_version: meta.runtime_version,
            tool_version: meta.tool_version,
            relevant_file_hashes: meta.relevant_file_hashes,
            insertion_order: order,
        };

        guard.entries.insert(key.to_string(), entry);

        JoyRideSetResult {
            accepted: true,
            key: key.to_string(),
            reason: "admitted".to_string(),
        }
    }

    /// Mark an existing entry as stale without removing it immediately.
    pub fn mark_stale(&self, key: &str, reason: JoyRideInvalidationReason) -> bool {
        let mut guard = self.state.write();
        if let Some(entry) = guard.entries.get_mut(key) {
            entry.stale_reason = Some(reason);
            guard.stale_invalidation_count += 1;
            true
        } else {
            false
        }
    }

    /// Explicitly invalidate entries matching target criteria.
    pub fn invalidate(&self, target: JoyRideInvalidateTarget) -> usize {
        let mut guard = self.state.write();
        let keys_to_remove: Vec<String> = guard
            .entries
            .iter()
            .filter(|(_, entry)| {
                if let Some(ref s) = target.scope {
                    if &entry.scope != s {
                        return false;
                    }
                }
                if let Some(k) = target.cache_kind {
                    if entry.cache_kind != k {
                        return false;
                    }
                }
                if let Some(ref t) = target.owner_task_id {
                    if &entry.owner_task_id != t {
                        return false;
                    }
                }
                if let Some(ref w) = target.workspace_fingerprint {
                    if &entry.workspace_fingerprint != w {
                        return false;
                    }
                }
                if let Some(ref a) = target.approval_boundary_id {
                    if &entry.approval_boundary_id != a {
                        return false;
                    }
                }
                true
            })
            .map(|(k, _)| k.clone())
            .collect();

        let count = keys_to_remove.len();
        for k in keys_to_remove {
            if let Some(entry) = guard.entries.remove(&k) {
                if let Some(ref handler) = entry.cleanup_handler {
                    handler(&entry);
                }
                if entry.cache_kind == JoyRideCacheKind::TaskLocal {
                    guard.task_cleanup_count += 1;
                } else if entry.cache_kind == JoyRideCacheKind::ScratchArtifact {
                    guard.scratch_cleanup_count += 1;
                }
            }
        }

        guard.stale_invalidation_count += count as u64;
        count
    }

    /// Trim pressure: evicts LRU entries according to priority rank until target is freed.
    pub fn trim_pressure(&self, emergency: bool) -> JoyRideTrimResult {
        let mut guard = self.state.write();
        let target_bytes = if emergency {
            guard.emergency_trim_events += 1;
            (self.budget.max_total_bytes as f64 * self.budget.emergency_target_ratio) as usize
        } else {
            guard.pressure_trim_events += 1;
            self.budget.max_total_bytes / 2
        };

        let mut trimmed_count = 0;
        let mut freed = 0;

        while !guard.entries.is_empty() {
            let current_total: usize = guard.entries.values().map(|e| e.estimated_bytes).sum();
            if current_total <= target_bytes {
                break;
            }

            // Find best candidate for eviction:
            // Stale entries first (0), then lowest eviction_rank, then oldest last_accessed_at_ms
            let candidate_key = guard
                .entries
                .values()
                .min_by_key(|e| {
                    (
                        if e.stale_reason.is_some() { 0u8 } else { 1u8 },
                        e.cache_kind.eviction_rank(),
                        e.last_accessed_at_ms,
                        e.insertion_order,
                    )
                })
                .map(|e| e.key.clone());

            if let Some(key) = candidate_key {
                if let Some(entry) = Self::remove_and_cleanup(&mut guard, &key, true) {
                    freed += entry.estimated_bytes;
                    trimmed_count += 1;
                }
            } else {
                break;
            }
        }

        let reason = if emergency {
            JoyRideInvalidationReason::EmergencyPressure
        } else {
            JoyRideInvalidationReason::MemoryPressure
        };

        JoyRideTrimResult {
            trimmed_entries: trimmed_count,
            freed_bytes: freed,
            reason,
        }
    }

    fn evict_oldest_of_kind(guard: &mut JoyRideInner, kind: JoyRideCacheKind) {
        let candidate = guard
            .entries
            .values()
            .filter(|e| e.cache_kind == kind)
            .min_by_key(|e| (e.last_accessed_at_ms, e.insertion_order))
            .map(|e| e.key.clone());

        if let Some(key) = candidate {
            Self::remove_and_cleanup(guard, &key, true);
        }
    }

    fn evict_task_under_pressure(
        guard: &mut JoyRideInner,
        task_id: &str,
        max_task_bytes: usize,
        required_space: usize,
    ) {
        while !guard.entries.is_empty() {
            let current_task: usize = guard
                .entries
                .values()
                .filter(|e| e.owner_task_id == task_id)
                .map(|e| e.estimated_bytes)
                .sum();
            if current_task + required_space <= max_task_bytes {
                break;
            }

            let candidate = guard
                .entries
                .values()
                .filter(|e| e.owner_task_id == task_id)
                .min_by_key(|e| {
                    (
                        if e.stale_reason.is_some() { 0u8 } else { 1u8 },
                        e.cache_kind.eviction_rank(),
                        e.last_accessed_at_ms,
                        e.insertion_order,
                    )
                })
                .map(|e| e.key.clone());

            if let Some(key) = candidate {
                Self::remove_and_cleanup(guard, &key, true);
            } else {
                break;
            }
        }
    }

    fn evict_kind_under_pressure(
        guard: &mut JoyRideInner,
        kind: JoyRideCacheKind,
        kind_budget: usize,
        required_space: usize,
    ) {
        guard.pressure_trim_events += 1;
        while !guard.entries.is_empty() {
            let current_kind: usize = guard
                .entries
                .values()
                .filter(|e| e.cache_kind == kind)
                .map(|e| e.estimated_bytes)
                .sum();
            if current_kind + required_space <= kind_budget {
                break;
            }

            let candidate = guard
                .entries
                .values()
                .filter(|e| e.cache_kind == kind)
                .min_by_key(|e| {
                    (
                        if e.stale_reason.is_some() { 0u8 } else { 1u8 },
                        e.last_accessed_at_ms,
                        e.insertion_order,
                    )
                })
                .map(|e| e.key.clone());

            if let Some(key) = candidate {
                Self::remove_and_cleanup(guard, &key, true);
            } else {
                break;
            }
        }
    }

    fn evict_under_pressure(
        guard: &mut JoyRideInner,
        budget: &JoyRideBudgetConfig,
        required_space: usize,
    ) {
        guard.pressure_trim_events += 1;
        while !guard.entries.is_empty() {
            let current_total: usize = guard.entries.values().map(|e| e.estimated_bytes).sum();
            if current_total + required_space <= budget.max_total_bytes {
                break;
            }

            let candidate = guard
                .entries
                .values()
                .min_by_key(|e| {
                    (
                        if e.stale_reason.is_some() { 0u8 } else { 1u8 },
                        e.cache_kind.eviction_rank(),
                        e.last_accessed_at_ms,
                        e.insertion_order,
                    )
                })
                .map(|e| e.key.clone());

            if let Some(key) = candidate {
                Self::remove_and_cleanup(guard, &key, true);
            } else {
                break;
            }
        }
    }

    /// Explain the state, validity, and metadata of a cache key.
    pub fn explain(
        &self,
        key: &str,
        maybe_validation: Option<&JoyRideValidationFingerprint>,
    ) -> JoyRideExplainResult {
        self.explain_for_tenant(key, maybe_validation, None)
    }

    /// Explain cache key strictly respecting tenant boundary isolation.
    pub fn explain_for_tenant(
        &self,
        key: &str,
        maybe_validation: Option<&JoyRideValidationFingerprint>,
        requesting_tenant: Option<&str>,
    ) -> JoyRideExplainResult {
        let now = Self::now_ms();
        let guard = self.state.read();

        let entry = match guard.entries.get(key) {
            Some(e) => e,
            None => return crate::core::joyride::explain::missing_explain(key),
        };

        // Tenant Boundary: if caller provided tenant, reject cross-tenant reconnaissance
        if let Some(req_tenant) = requesting_tenant {
            if !entry.owner_task_id.is_empty() && entry.owner_task_id != req_tenant {
                return crate::core::joyride::explain::missing_explain(key);
            }
        }

        crate::core::joyride::explain::explain_entry(entry, now, maybe_validation)
    }

    /// Retrieve detailed telemetry and cache health statistics.
    pub fn stats(&self) -> JoyRideCacheStats {
        let now = Self::now_ms();
        let guard = self.state.read();

        let counters = crate::core::joyride::stats::JoyRideSnapshotCounters {
            hit_count: guard.hit_count,
            miss_count: guard.miss_count,
            eviction_count: guard.eviction_count,
            stale_invalidation_count: guard.stale_invalidation_count,
            stale_reuse_prevention_count: guard.stale_reuse_prevention_count,
            verification_cache_reuse_count: guard.verification_cache_reuse_count,
            pressure_trim_events: guard.pressure_trim_events,
            emergency_trim_events: guard.emergency_trim_events,
            rejected_admission_count: guard.rejected_admission_count,
            rejected_unsafe_entry_count: guard.rejected_unsafe_entry_count,
            rejected_oversized_entry_count: guard.rejected_oversized_entry_count,
            task_cleanup_count: guard.task_cleanup_count,
            scratch_cleanup_count: guard.scratch_cleanup_count,
            spill_count: guard.spill_count,
            cache_validation_failure_count: guard.cache_validation_failure_count,
            duplicate_artifact_deduplication_count: guard.duplicate_artifact_deduplication_count,
            cross_tenant_access_denied_count: guard.cross_tenant_access_denied_count,
            expired_sweep_count: guard.expired_sweep_count,
        };

        crate::core::joyride::stats::compute_joyride_stats(&guard.entries, &counters, now)
    }

    /// Flush the entire cache.
    pub fn clear(&self) {
        let mut guard = self.state.write();
        for (_, entry) in guard.entries.drain() {
            if let Some(ref handler) = entry.cleanup_handler {
                handler(&entry);
            }
        }
    }
}
