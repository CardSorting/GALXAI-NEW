// [LAYER: CORE]
//! Core platform authentication, RBAC authorization, and scoped API token orchestration.

use crate::domain::{
    list_platform_role_definitions, permissions_for_platform_role, required_platform_permission,
    CreateScopedTokenRequest, FabricError, IssuedScopedTokenResponse, PlatformAuditRecord,
    PlatformAuthPrincipal, PlatformAuthSessionResponse, PlatformLoginRequest, PlatformRoleInfo,
    PlatformSignupRequest, ScopedTokenSummary,
};
use crate::execution::HeavensFabric;

impl HeavensFabric {
    pub fn auth_signup(
        &self,
        req: PlatformSignupRequest,
    ) -> Result<PlatformAuthSessionResponse, FabricError> {
        self.ledger.signup_platform_account(req)
    }

    pub fn auth_login(
        &self,
        req: PlatformLoginRequest,
    ) -> Result<PlatformAuthSessionResponse, FabricError> {
        self.ledger.login_platform_account(req)
    }

    pub fn auth_logout(&self, bearer_token: &str) -> Result<(), FabricError> {
        self.ledger.logout_platform_token(bearer_token)
    }

    pub fn authenticate_principal(
        &self,
        bearer_token: &str,
    ) -> Result<PlatformAuthPrincipal, FabricError> {
        self.ledger.authenticate_principal(bearer_token)
    }

    pub fn principal_for_trusted_edge(
        &self,
        tenant_id: &str,
        role_id: Option<&str>,
        account_id: Option<&str>,
        permissions_header: Option<&str>,
    ) -> Result<PlatformAuthPrincipal, FabricError> {
        let resolved_role = role_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(FabricError::Unauthorized)?;
        let base_permissions =
            permissions_for_platform_role(resolved_role).ok_or(FabricError::Unauthorized)?;
        let permissions = match permissions_header.map(str::trim).filter(|s| !s.is_empty()) {
            Some(hdr) => {
                let allowed: std::collections::HashSet<&str> = hdr
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect();
                base_permissions
                    .into_iter()
                    .filter(|p| allowed.contains(p.as_str()))
                    .collect()
            }
            None => base_permissions,
        };
        let clean_tid = crate::domain::TenantId::parse(tenant_id)?;
        if !self
            .ledger
            .get_tenant_status(clean_tid.as_str())
            .is_executable()
        {
            return Err(FabricError::Forbidden(
                "tenant is suspended or restricted".to_string(),
            ));
        }
        let plan_tier = self.ledger.get_tenant_tier(clean_tid.as_str()).tier;
        Ok(PlatformAuthPrincipal {
            tenant_id: clean_tid.as_str().to_string(),
            account_id: account_id
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string),
            email: None,
            display_name: None,
            role_id: resolved_role.to_string(),
            permissions,
            plan_tier,
            token_id: None,
            application_id: None,
            tenant_application_id: None,
        })
    }

    pub fn authorize_principal_route(
        &self,
        principal: &PlatformAuthPrincipal,
        method: &str,
        pathname: &str,
    ) -> Result<(), FabricError> {
        let Some(needed) = required_platform_permission(method, pathname) else {
            return Ok(());
        };
        if principal.permissions.iter().any(|p| p == needed) {
            return Ok(());
        }
        self.ledger.record_platform_auth_audit(
            principal,
            needed,
            "route",
            Some(format!("{method} {pathname}")),
            "denied",
            Some(format!(
                "role '{}' lacks permission '{needed}'",
                principal.role_id
            )),
        );
        Err(FabricError::Forbidden(format!(
            "role '{}' lacks permission '{needed}'",
            principal.role_id
        )))
    }

    pub fn auth_issue_token(
        &self,
        principal: &PlatformAuthPrincipal,
        req: CreateScopedTokenRequest,
    ) -> Result<IssuedScopedTokenResponse, FabricError> {
        self.ledger.issue_scoped_token(principal, req)
    }

    pub fn auth_list_tokens(&self, tenant_id: &str) -> Vec<ScopedTokenSummary> {
        self.ledger.list_scoped_tokens(tenant_id)
    }

    pub fn auth_revoke_token(
        &self,
        principal: &PlatformAuthPrincipal,
        token_id: &str,
    ) -> Result<(), FabricError> {
        self.ledger.revoke_scoped_token(principal, token_id)
    }

    pub fn auth_list_roles(&self) -> Vec<PlatformRoleInfo> {
        list_platform_role_definitions()
    }

    pub fn auth_list_audit(&self, tenant_id: &str) -> Vec<PlatformAuditRecord> {
        self.ledger.list_platform_auth_audit(tenant_id)
    }
}
