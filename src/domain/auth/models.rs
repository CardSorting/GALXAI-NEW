// [LAYER: DOMAIN]
//! Public platform authentication principal, sign-up, and login contracts.

use serde::{Deserialize, Serialize};

use crate::domain::quota::InferenceTierKind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformAuthPrincipal {
    pub tenant_id: String,
    pub account_id: Option<String>,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub role_id: String,
    pub permissions: Vec<String>,
    pub plan_tier: InferenceTierKind,
    pub token_id: Option<String>,
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub tenant_application_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlatformSignupRequest {
    pub email: String,
    pub display_name: String,
    pub password: String,
    #[serde(default)]
    pub workspace_name: Option<String>,
    #[serde(default)]
    pub plan_tier: Option<InferenceTierKind>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlatformLoginRequest {
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub tenant_id: Option<String>,
}
