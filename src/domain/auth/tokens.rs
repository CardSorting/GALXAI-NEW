// [LAYER: DOMAIN]
//! Scoped API token summary, revocation, and authorization audit record contracts.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopedTokenSummary {
    pub token_id: String,
    pub tenant_id: String,
    pub account_id: Option<String>,
    pub role_id: String,
    pub label: String,
    pub permissions: Vec<String>,
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
    pub expires_at: Option<String>,
    pub revoked_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RevokeTokenRequest {
    pub token_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformAuditRecord {
    pub event_id: String,
    pub tenant_id: String,
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
    pub actor_account_id: Option<String>,
    pub actor_role_id: String,
    pub action: String,
    pub target_type: String,
    pub target_id: Option<String>,
    pub outcome: String,
    pub reason: Option<String>,
    pub created_at: String,
}
