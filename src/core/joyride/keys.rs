// [LAYER: CORE]
//! Stable JoyRide cache key and fingerprint builders.
//!
//! Keys are deterministic, strongly typed, scoped, and SHA-256 fingerprinted.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::plumbing::crypto::sha256_hex;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoyRideKeyMaterial {
    pub key: String,
    pub fingerprint: String,
    pub namespace: String,
}

/// Canonicalizes a JSON value with lexicographically sorted keys and computes its SHA-256 hex digest.
pub fn create_joyride_fingerprint<T: Serialize>(value: &T) -> String {
    let val = serde_json::to_value(value).unwrap_or(serde_json::Value::Null);
    let canonical = canonicalize_json(&val);
    let serialized = serde_json::to_string(&canonical).unwrap_or_default();
    sha256_hex(serialized.as_bytes())
}

fn canonicalize_json(val: &serde_json::Value) -> serde_json::Value {
    match val {
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(canonicalize_json).collect())
        }
        serde_json::Value::Object(map) => {
            let mut sorted = serde_json::Map::new();
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            for k in keys {
                if let Some(v) = map.get(k) {
                    sorted.insert(k.clone(), canonicalize_json(v));
                }
            }
            serde_json::Value::Object(sorted)
        }
        other => other.clone(),
    }
}

pub fn create_joyride_key<T: Serialize>(namespace: &str, parts: &T) -> JoyRideKeyMaterial {
    let wrapper = serde_json::json!({
        "namespace": namespace,
        "parts": parts,
    });
    let fingerprint = create_joyride_fingerprint(&wrapper);
    JoyRideKeyMaterial {
        key: format!("joyride:{namespace}:{fingerprint}"),
        fingerprint,
        namespace: namespace.to_string(),
    }
}

pub fn create_command_result_cache_key(
    command: &str,
    cwd: &str,
    environment_fingerprint: &str,
) -> JoyRideKeyMaterial {
    create_joyride_key(
        "command-result",
        &serde_json::json!({
            "command": command,
            "cwd": cwd,
            "environmentFingerprint": environment_fingerprint,
        }),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn create_verification_cache_key(
    command: &str,
    cwd: &str,
    dependency_fingerprint: &str,
    lockfile_fingerprint: &str,
    relevant_file_hashes: &BTreeMap<String, String>,
    environment_fingerprint: &str,
    approval_boundary_id: &str,
    git_head: &str,
) -> JoyRideKeyMaterial {
    create_joyride_key(
        "verification",
        &serde_json::json!({
            "command": command,
            "cwd": cwd,
            "dependencyFingerprint": dependency_fingerprint,
            "lockfileFingerprint": lockfile_fingerprint,
            "relevantFileHashes": relevant_file_hashes,
            "environmentFingerprint": environment_fingerprint,
            "approvalBoundaryId": approval_boundary_id,
            "gitHead": git_head,
        }),
    )
}

pub fn create_scratch_artifact_cache_key(
    task_id: &str,
    artifact_kind: &str,
    content_hash: &str,
    generation: u64,
    cleanup_policy: &str,
) -> JoyRideKeyMaterial {
    create_joyride_key(
        "scratch-artifact",
        &serde_json::json!({
            "taskId": task_id,
            "artifactKind": artifact_kind,
            "contentHash": content_hash,
            "generation": generation,
            "cleanupPolicy": cleanup_policy,
        }),
    )
}

pub fn create_run_hot_cache_key(
    tenant_id: &str,
    run_id: &str,
    artifact: &str,
) -> JoyRideKeyMaterial {
    create_joyride_key(
        "run-hot",
        &serde_json::json!({
            "tenantId": tenant_id,
            "runId": run_id,
            "artifact": artifact,
        }),
    )
}

/// Boundary-aware secret and credential detector for JoyRide cache admission control.
pub fn contains_sensitive_secrets(text: &str) -> bool {
    let exact_patterns = [
        "sk-ant-",
        "AIza",
        "ghp_",
        "xoxb-",
        "xoxp-",
        "AKIA",
        "Bearer ",
        "-----BEGIN PRIVATE KEY-----",
        "-----BEGIN RSA PRIVATE KEY-----",
    ];
    for p in &exact_patterns {
        if text.contains(p) {
            return true;
        }
    }

    // Boundary-aware OpenAI key detection:
    // Must NOT match English words ending with 'sk-' (e.g. "task-", "disk-", "risk-", "flask-").
    // Must match authentic OpenAI secret keys (e.g. "sk-proj-", "sk-admin-", "sk-svcacct-",
    // or standalone "sk-" followed by at least 15 base64/hex characters).
    for (idx, _) in text.match_indices("sk-") {
        let is_word_continuation = if idx > 0 {
            text[..idx]
                .chars()
                .last()
                .map(|c| c.is_alphanumeric())
                .unwrap_or(false)
        } else {
            false
        };
        if !is_word_continuation {
            let remainder = &text[idx + 3..];
            if remainder.starts_with("proj-")
                || remainder.starts_with("svcacct-")
                || remainder.starts_with("admin-")
                || (remainder.chars().take(15).count() >= 15
                    && remainder
                        .chars()
                        .take(15)
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            {
                return true;
            }
        }
    }

    false
}
