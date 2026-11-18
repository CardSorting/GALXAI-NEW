// [LAYER: DOMAIN]
//! Platform authentication session and scoped token issuance contracts.

use serde::{Deserialize, Serialize};

use crate::domain::quota::InferenceTierKind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformAuthSessionResponse {
    pub account_id: String,
    pub email: String,
    pub display_name: String,
    pub tenant_id: String,
    pub tenant_name: String,
    pub tenant_slug: String,
    pub plan_tier: InferenceTierKind,
    pub role_id: String,
    pub permissions: Vec<String>,
    pub token_id: String,
    pub bearer_token: String,
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateScopedTokenRequest {
    pub label: String,
    pub role_id: String,
    #[serde(default)]
    pub scopes_override: Option<Vec<String>>,
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
    #[serde(default)]
    pub expires_in_hours: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuedScopedTokenResponse {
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
    pub bearer_token: String,
    pub expires_at: Option<String>,
    pub created_at: String,
}
