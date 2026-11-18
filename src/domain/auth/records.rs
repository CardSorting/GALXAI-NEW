// [LAYER: DOMAIN]
//! Persisted internal ledger records for GALXAI platform accounts, tenants, and API tokens.

use serde::{Deserialize, Serialize};

use crate::domain::quota::InferenceTierKind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformAccountRecord {
    pub account_id: String,
    pub email: String,
    pub display_name: String,
    pub password_hash: String,
    pub status: String,
    pub primary_tenant_id: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformTenantRecord {
    pub tenant_id: String,
    pub name: String,
    pub slug: String,
    pub plan_tier: InferenceTierKind,
    pub status: String,
    pub owner_account_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformApiTokenRecord {
    pub token_hash: String,
    pub token_id: String,
    pub tenant_id: String,
    pub account_id: Option<String>,
    pub role_id: String,
    pub label: String,
    pub scopes_override: Option<Vec<String>>,
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
    pub expires_at: Option<String>,
    pub revoked_at: Option<String>,
    pub created_at: String,
}
