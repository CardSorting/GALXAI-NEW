// [LAYER: DOMAIN]
use serde::{Deserialize, Serialize};

/// Normalized replay row. It deliberately has no payload, prompt, response, or credential fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NormalizedReplayRecord {
    pub request_id: String,
    pub tenant_pseudonym: String,
    pub identity_digest: String,
    pub arrival_ms: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub payload_bytes: u64,
    pub cache_safe: bool,
    pub side_effecting: bool,
    pub freshness_class: String,
    pub workload_label: String,
}
