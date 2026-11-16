// [LAYER: CORE]
//! Cache explainability, validity diagnostics, and inspection helpers.
//!
//! Provides structured explanation for cache hits, misses, TTL expiration,
//! fingerprint drift, and tenant boundary verification.

use crate::core::joyride::types::{
    JoyRideCacheEntry, JoyRideExplainResult, JoyRideInvalidationReason,
    JoyRideValidationFingerprint, JoyRideValidity,
};

/// Generates a missing explanation record for keys that do not exist or are denied access.
pub fn missing_explain(key: &str) -> JoyRideExplainResult {
    JoyRideExplainResult {
        exists: false,
        key: key.to_string(),
        cache_kind: None,
        owner_task_id: None,
        scope: None,
        admission_reason: None,
        validity: JoyRideValidity::Missing,
        stale_reason: None,
        created_at_ms: None,
        last_accessed_at_ms: None,
        expires_at_ms: None,
        ttl_ms: None,
        age_ms: None,
        estimated_bytes: None,
        can_evict: false,
        durability: None,
        safety_classification: None,
        invalidation_reasons: Vec::new(),
        workspace_fingerprint: None,
        approval_boundary_id: None,
        generation: None,
        fingerprint: None,
        access_count: None,
    }
}

/// Sovereign 11-point validation function verifying cache validity against context.
/// Returns true if valid, false if drift or mismatch is detected.
pub fn validate_fingerprint(entry: &JoyRideCacheEntry, vf: &JoyRideValidationFingerprint) -> bool {
    // 1. workspace_fingerprint
    if let Some(ref w_fp) = vf.workspace_fingerprint {
        if !entry.workspace_fingerprint.is_empty() && &entry.workspace_fingerprint != w_fp {
            return false;
        }
    }
    // 2. fingerprint
    if let Some(ref fp) = vf.fingerprint {
        if !entry.fingerprint.is_empty() && &entry.fingerprint != fp {
            return false;
        }
    }
    // 3. approval_boundary_id
    if let Some(ref ab) = vf.approval_boundary_id {
        if !entry.approval_boundary_id.is_empty() && &entry.approval_boundary_id != ab {
            return false;
        }
    }
    // 4. generation
    if let Some(gen) = vf.generation {
        if entry.generation > 0 && entry.generation != gen {
            return false;
        }
    }
    // 5. dependency_fingerprint
    if let Some(ref dep_fp) = vf.dependency_fingerprint {
        if let Some(ref e_dep) = entry.dependency_fingerprint {
            if e_dep != dep_fp {
                return false;
            }
        } else {
            return false;
        }
    }
    // 6. lockfile_fingerprint
    if let Some(ref lock_fp) = vf.lockfile_fingerprint {
        if let Some(ref e_lock) = entry.lockfile_fingerprint {
            if e_lock != lock_fp {
                return false;
            }
        } else {
            return false;
        }
    }
    // 7. git_head
    if let Some(ref git) = vf.git_head {
        if let Some(ref e_git) = entry.git_head {
            if e_git != git {
                return false;
            }
        } else {
            return false;
        }
    }
    // 8. environment_fingerprint
    if let Some(ref env) = vf.environment_fingerprint {
        if let Some(ref e_env) = entry.environment_fingerprint {
            if e_env != env {
                return false;
            }
        } else {
            return false;
        }
    }
    // 9. runtime_version
    if let Some(ref rv) = vf.runtime_version {
        if let Some(ref e_rv) = entry.runtime_version {
            if e_rv != rv {
                return false;
            }
        } else {
            return false;
        }
    }
    // 10. tool_version
    if let Some(ref tv) = vf.tool_version {
        if let Some(ref e_tv) = entry.tool_version {
            if e_tv != tv {
                return false;
            }
        } else {
            return false;
        }
    }
    // 11. relevant_file_hashes
    if let Some(ref rf_hashes) = vf.relevant_file_hashes {
        if let Some(ref e_hashes) = entry.relevant_file_hashes {
            for (file, expected_hash) in rf_hashes {
                if let Some(actual_hash) = e_hashes.get(file) {
                    if actual_hash != expected_hash {
                        return false;
                    }
                } else {
                    return false;
                }
            }
        } else if !rf_hashes.is_empty() {
            return false;
        }
    }
    true
}

/// Evaluates an existing cache entry and builds a detailed diagnostic report.
pub fn explain_entry(
    entry: &JoyRideCacheEntry,
    now: u64,
    maybe_validation: Option<&JoyRideValidationFingerprint>,
) -> JoyRideExplainResult {
    let age_ms = now.saturating_sub(entry.created_at_ms);
    let expires_at_ms = if entry.ttl_ms > 0 {
        Some(entry.created_at_ms.saturating_add(entry.ttl_ms))
    } else {
        None
    };

    let is_expired = entry.ttl_ms > 0 && now > entry.created_at_ms.saturating_add(entry.ttl_ms);
    let mut stale_reason = entry.stale_reason.clone();
    if is_expired && stale_reason.is_none() {
        stale_reason = Some(JoyRideInvalidationReason::TtlExpired);
    }

    let validity = if is_expired {
        JoyRideValidity::Expired
    } else if stale_reason.is_some() {
        JoyRideValidity::Stale
    } else {
        let valid = maybe_validation
            .map(|vf| validate_fingerprint(entry, vf))
            .unwrap_or(true);
        if !valid {
            if stale_reason.is_none() {
                stale_reason = Some(JoyRideInvalidationReason::ValidationFailed);
            }
            JoyRideValidity::Stale
        } else {
            JoyRideValidity::Valid
        }
    };

    JoyRideExplainResult {
        exists: true,
        key: entry.key.clone(),
        cache_kind: Some(entry.cache_kind),
        owner_task_id: Some(entry.owner_task_id.clone()),
        scope: Some(entry.scope.clone()),
        admission_reason: Some(entry.admission_reason.clone()),
        validity,
        stale_reason,
        created_at_ms: Some(entry.created_at_ms),
        last_accessed_at_ms: Some(entry.last_accessed_at_ms),
        expires_at_ms,
        ttl_ms: Some(entry.ttl_ms),
        age_ms: Some(age_ms),
        estimated_bytes: Some(entry.estimated_bytes),
        can_evict: true,
        durability: Some(entry.durability),
        safety_classification: Some(entry.safety_classification),
        invalidation_reasons: entry.invalidation_reasons.clone(),
        workspace_fingerprint: Some(entry.workspace_fingerprint.clone()),
        approval_boundary_id: Some(entry.approval_boundary_id.clone()),
        generation: Some(entry.generation),
        fingerprint: Some(entry.fingerprint.clone()),
        access_count: Some(entry.access_count),
    }
}
