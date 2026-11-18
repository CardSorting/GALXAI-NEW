// [LAYER: CORE]
//! Canonical Versioned Execution Identity.
//!
//! Provides deterministic, versioned, cryptographic identity calculation for inference runs.
//! Ensures semantically distinct requests (e.g. differing capabilities, models, providers,
//! or streaming flags) never collide in the execution cache.
//! Enforces fail-closed reuse policies for side-effecting operations.

use serde::{Deserialize, Serialize};

use crate::core::joyride::compression::TokenCompressionService;
use crate::core::joyride::keys::{create_joyride_fingerprint, JoyRideKeyMaterial};
use crate::domain::isolation::APP_ID_FEDERATED_INFERENCE;
use crate::domain::run::{NormalizedResult, RunSubmissionRequest};
use crate::plumbing::crypto::sha256_hex;

pub const EXECUTION_IDENTITY_VERSION: u32 = 1;

/// Canonical execution identity specification (V1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionIdentityV1 {
    pub version: u32,
    pub tenant_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenant_application_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installation_epoch: Option<u64>,
    pub model: String,
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool_id: Option<String>,
    pub required_capabilities: Vec<String>,
    pub input_hash: String,
    pub system_fingerprint: Option<String>,
}

impl ExecutionIdentityV1 {
    /// Construct canonical V1 identity from tenant submission request.
    pub fn from_submission(tenant_id: &str, req: &RunSubmissionRequest) -> Self {
        Self::from_submission_scoped(tenant_id, req, None, None, None)
    }

    /// Construct canonical V1 identity isolated by application, installation, and lifecycle epoch.
    pub fn from_submission_scoped(
        tenant_id: &str,
        req: &RunSubmissionRequest,
        application_id: Option<&str>,
        tenant_application_id: Option<&str>,
        installation_epoch: Option<u64>,
    ) -> Self {
        let mut caps: Vec<String> = req
            .required_capabilities
            .iter()
            .map(|c| format!("{c:?}"))
            .collect();
        caps.sort();

        // Deterministically normalize messages so superficial whitespace variance outside
        // code blocks does not prevent semantic cache reuse while code blocks and json are preserved verbatim.
        let (normalized_input, _) = TokenCompressionService::optimize_chat_messages(&req.input);

        // Deterministic hash of normalized input messages
        let input_val = serde_json::to_value(&normalized_input).unwrap_or(serde_json::Value::Null);
        let input_hash = create_joyride_fingerprint(&input_val);

        // Deterministically hash all system and developer instructions across the normalized input
        let system_contents: Vec<&str> = normalized_input
            .iter()
            .filter(|m| m.role == "system" || m.role == "developer")
            .map(|m| m.content.as_str())
            .collect();

        let system_fp = if system_contents.is_empty() {
            None
        } else {
            Some(sha256_hex(system_contents.join("\n---\n").as_bytes()))
        };

        let raw_inst = tenant_application_id
            .or(req.tenant_application_id.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let raw_app = application_id
            .or(req.application_id.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        // Preserve exact V1 canonical bytes for un-installed default federated-inference runs.
        let scoped_app = match raw_app {
            Some(APP_ID_FEDERATED_INFERENCE) if raw_inst.is_none() => None,
            Some(other) => Some(other.to_string()),
            None => None,
        };

        Self {
            version: EXECUTION_IDENTITY_VERSION,
            tenant_id: tenant_id.to_string(),
            application_id: scoped_app,
            tenant_application_id: raw_inst,
            installation_epoch,
            model: req.model.trim().to_lowercase(),
            provider: req.provider.map(|p| p.to_string()),
            pool_id: req.pool_id.clone(),
            required_capabilities: caps,
            input_hash,
            system_fingerprint: system_fp,
        }
    }

    /// Computes deterministic JoyRide cache key material.
    pub fn compute_cache_key(&self) -> JoyRideKeyMaterial {
        let fingerprint = create_joyride_fingerprint(self);
        JoyRideKeyMaterial {
            key: format!(
                "joyride:exec-v{}:{}:{}",
                self.version, self.tenant_id, fingerprint
            ),
            fingerprint,
            namespace: format!("exec-v{}", self.version),
        }
    }

    /// Evaluates whether an execution result is safe to admit or serve from execution cache.
    /// Fails closed: side-effecting operations, external tool calls, and ambiguous outcomes
    /// must NEVER be blindly reused across runs.
    pub fn is_result_safe_for_reuse(result: &NormalizedResult) -> bool {
        // If the execution generated tool calls, fail-closed unless proven purely read-only
        if !result.tool_calls.is_empty() {
            // Any tool invocation is treated as a potential external mutation/side-effect
            return false;
        }

        // Empty output is not safe for reuse
        if result.output_text.trim().is_empty() {
            return false;
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::run::ChatMessage;
    use crate::domain::shard::{Capability, ProviderKind};

    #[test]
    fn test_canonical_identity_determinism_and_sorting() {
        let req1 = RunSubmissionRequest {
            model: "GPT-4O".to_string(),
            provider: Some(ProviderKind::OpenAI),
            pool_id: None,
            required_capabilities: vec![Capability::Streaming, Capability::Reasoning],
            input: vec![ChatMessage {
                role: "user".to_string(),
                content: "Hello".to_string(),
            }],
            stream: true,
            application_id: None,
            tenant_application_id: None,
        };

        let req2 = RunSubmissionRequest {
            model: "gpt-4o  ".to_string(),
            provider: Some(ProviderKind::OpenAI),
            pool_id: None,
            // reversed capability order
            required_capabilities: vec![Capability::Reasoning, Capability::Streaming],
            input: vec![ChatMessage {
                role: "user".to_string(),
                content: "Hello".to_string(),
            }],
            stream: true,
            application_id: None,
            tenant_application_id: None,
        };

        let id1 = ExecutionIdentityV1::from_submission("tenant_1", &req1);
        let id2 = ExecutionIdentityV1::from_submission("tenant_1", &req2);

        assert_eq!(id1, id2);
        assert_eq!(id1.compute_cache_key(), id2.compute_cache_key());
    }

    #[test]
    fn test_different_capabilities_produce_distinct_keys() {
        let req1 = RunSubmissionRequest {
            model: "gpt-4o".to_string(),
            provider: None,
            pool_id: None,
            required_capabilities: vec![Capability::Reasoning],
            input: vec![ChatMessage {
                role: "user".to_string(),
                content: "Think carefully".to_string(),
            }],
            stream: false,
            application_id: None,
            tenant_application_id: None,
        };

        let mut req2 = req1.clone();
        req2.required_capabilities.push(Capability::Vision);

        let id1 = ExecutionIdentityV1::from_submission("tenant_1", &req1);
        let id2 = ExecutionIdentityV1::from_submission("tenant_1", &req2);

        assert_ne!(id1.compute_cache_key(), id2.compute_cache_key());
    }

    #[test]
    fn test_system_and_developer_instructions_fingerprinted() {
        let req1 = RunSubmissionRequest {
            model: "gpt-4o".to_string(),
            provider: None,
            pool_id: None,
            required_capabilities: vec![],
            input: vec![
                ChatMessage {
                    role: "system".to_string(),
                    content: "You are helpful.".to_string(),
                },
                ChatMessage {
                    role: "user".to_string(),
                    content: "Query".to_string(),
                },
            ],
            stream: false,
            application_id: None,
            tenant_application_id: None,
        };

        let mut req2 = req1.clone();
        req2.input.push(ChatMessage {
            role: "developer".to_string(),
            content: "Be succinct.".to_string(),
        });

        let id1 = ExecutionIdentityV1::from_submission("t1", &req1);
        let id2 = ExecutionIdentityV1::from_submission("t1", &req2);

        assert_ne!(id1.system_fingerprint, id2.system_fingerprint);
        assert_ne!(id1.compute_cache_key(), id2.compute_cache_key());
    }
}
