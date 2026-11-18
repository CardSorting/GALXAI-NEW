// [LAYER: INFRASTRUCTURE]
//! Platform account sign-up, login, scoped API token lifecycle, RBAC principal resolution,
//! and authorization audit logging for `D1Ledger`.

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::domain::types::{
    normalize_and_validate_email, permissions_for_platform_role, slugify_tenant_name,
    AccountTierQuota, ApplicationId, CreateScopedTokenRequest, FabricError, InferenceTierKind,
    IssuedScopedTokenResponse, PlatformAccountRecord, PlatformApiTokenRecord, PlatformAuditRecord,
    PlatformAuthPrincipal, PlatformAuthSessionResponse, PlatformLoginRequest,
    PlatformSignupRequest, PlatformTenantRecord, ScopedTokenSummary, TenantApplicationId,
    TenantLifecycleStatus, ALL_PLATFORM_PERMISSIONS,
};
use crate::ledger::{D1Ledger, LedgerWalEntry};
use crate::plumbing::crypto::{
    constant_time_dummy_verify, constant_time_eq, hash_password_salted, random_session_token,
    sha256_hex, verify_password_salted,
};

const AUTH_LOCKOUT_THRESHOLD: u32 = 5;
const AUTH_LOCKOUT_SECS: i64 = 900;

fn effective_permissions_for_record(rec: &PlatformApiTokenRecord) -> Vec<String> {
    let base = permissions_for_platform_role(&rec.role_id).unwrap_or_default();
    match &rec.scopes_override {
        Some(allowed) => base
            .into_iter()
            .filter(|perm| allowed.iter().any(|a| a == perm))
            .collect(),
        None => base,
    }
}

fn is_token_expired(expires_at: Option<&str>, now: DateTime<Utc>) -> bool {
    let Some(raw) = expires_at else {
        return false;
    };
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc) <= now)
        .unwrap_or(true)
}

impl D1Ledger {
    /// Creates a new platform account, isolated tenant workspace, default tier assignment,
    /// and initial `tenant_owner` API bearer token.
    pub fn signup_platform_account(
        &self,
        req: PlatformSignupRequest,
    ) -> Result<PlatformAuthSessionResponse, FabricError> {
        let email = normalize_and_validate_email(&req.email)?;
        let display_name = req.display_name.trim().to_string();
        if display_name.is_empty() || display_name.len() > 120 {
            return Err(FabricError::BadRequest(
                "display_name must be between 1 and 120 characters".to_string(),
            ));
        }
        if req.password.len() < 8 || req.password.len() > 256 {
            return Err(FabricError::BadRequest(
                "password must be between 8 and 256 characters".to_string(),
            ));
        }
        let password_hash = hash_password_salted(&req.password)
            .map_err(|e| FabricError::EncryptionError(e.to_string()))?;

        let now = Utc::now().to_rfc3339();
        let account_id = format!("acct_{}", &Uuid::new_v4().simple().to_string()[..16]);
        let tenant_id = format!("ten_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let tenant_name = req
            .workspace_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 120)
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("{display_name}'s Workspace"));
        let tenant_slug = format!(
            "{}-{}",
            slugify_tenant_name(&tenant_name),
            &tenant_id[4..10]
        );
        let plan_tier = req.plan_tier.unwrap_or(InferenceTierKind::Standard);
        if plan_tier == InferenceTierKind::Enterprise {
            return Err(FabricError::Forbidden(
                "enterprise tier requires administrator provisioning".to_string(),
            ));
        }

        let bearer_token = random_session_token("gx_tok_");
        let token_hash = sha256_hex(bearer_token.as_bytes());
        let token_id = format!("tok_{}", &Uuid::new_v4().simple().to_string()[..16]);

        let account = PlatformAccountRecord {
            account_id: account_id.clone(),
            email: email.clone(),
            display_name: display_name.clone(),
            password_hash,
            status: "active".to_string(),
            primary_tenant_id: tenant_id.clone(),
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        let tenant = PlatformTenantRecord {
            tenant_id: tenant_id.clone(),
            name: tenant_name.clone(),
            slug: tenant_slug.clone(),
            plan_tier,
            status: "active".to_string(),
            owner_account_id: account_id.clone(),
            created_at: now.clone(),
        };
        let token = PlatformApiTokenRecord {
            token_hash: token_hash.clone(),
            token_id: token_id.clone(),
            tenant_id: tenant_id.clone(),
            account_id: Some(account_id.clone()),
            role_id: "tenant_owner".to_string(),
            label: "primary-owner".to_string(),
            scopes_override: None,
            application_id: None,
            tenant_application_id: None,
            expires_at: None,
            revoked_at: None,
            created_at: now.clone(),
        };
        let permissions = effective_permissions_for_record(&token);
        let assignment = AccountTierQuota {
            tenant_id: tenant_id.clone(),
            account_id: Some(account_id.clone()),
            tier: plan_tier,
            custom_max_shards: None,
            custom_daily_run_limit: None,
            custom_daily_token_limit: None,
        };
        let audit = PlatformAuditRecord {
            event_id: format!("aud_{}", Uuid::new_v4().simple()),
            tenant_id: tenant_id.clone(),
            application_id: None,
            tenant_application_id: None,
            actor_account_id: Some(account_id.clone()),
            actor_role_id: "tenant_owner".to_string(),
            action: "auth.signup".to_string(),
            target_type: "account".to_string(),
            target_id: Some(account_id.clone()),
            outcome: "allowed".to_string(),
            reason: None,
            created_at: now,
        };

        let mut guard = self.state.write();
        if guard.platform_accounts.values().any(|a| a.email == email) {
            return Err(FabricError::Conflict(
                "an account with this email already exists".to_string(),
            ));
        }

        let signup_entry = LedgerWalEntry::UpsertPlatformSignup {
            account,
            tenant,
            token,
            assignment,
        };
        Self::apply_wal_entry(&mut guard, signup_entry.clone());
        self.append_wal_locked(&signup_entry, &mut guard);
        let audit_entry = LedgerWalEntry::AppendPlatformAudit { record: audit };
        Self::apply_wal_entry(&mut guard, audit_entry.clone());
        self.append_wal_locked(&audit_entry, &mut guard);

        Ok(PlatformAuthSessionResponse {
            account_id,
            email,
            display_name,
            tenant_id,
            tenant_name,
            tenant_slug,
            plan_tier,
            role_id: "tenant_owner".to_string(),
            permissions,
            token_id,
            bearer_token,
            expires_at: None,
        })
    }

    /// Authenticates an existing platform account and issues a 24-hour `tenant_owner` session token.
    pub fn login_platform_account(
        &self,
        req: PlatformLoginRequest,
    ) -> Result<PlatformAuthSessionResponse, FabricError> {
        let email = normalize_and_validate_email(&req.email)?;
        if req.password.len() > 256 {
            constant_time_dummy_verify("galxai-oversized-password-guard");
            return Err(FabricError::Unauthorized);
        }
        let now_check = Utc::now();
        {
            let guard = self.state.read();
            if let Some((_, Some(until))) = guard.auth_login_failures.get(&email) {
                if *until > now_check {
                    return Err(FabricError::QuotaExceeded {
                        scope: "auth_login".to_string(),
                        detail: "account login temporarily locked after repeated failures; try again later".to_string(),
                    });
                }
            }
        }
        let acct_opt = {
            let guard = self.state.read();
            guard
                .platform_accounts
                .values()
                .find(|a| a.email == email)
                .cloned()
        };
        let Some(acct) = acct_opt else {
            constant_time_dummy_verify(&req.password);
            return Err(FabricError::Unauthorized);
        };
        if acct.status != "active" || !verify_password_salted(&req.password, &acct.password_hash) {
            let mut guard = self.state.write();
            let entry = guard.auth_login_failures.entry(email).or_insert((0, None));
            entry.0 = entry.0.saturating_add(1);
            if entry.0 >= AUTH_LOCKOUT_THRESHOLD {
                entry.1 = Some(Utc::now() + Duration::seconds(AUTH_LOCKOUT_SECS));
            }
            return Err(FabricError::Unauthorized);
        }
        {
            let mut guard = self.state.write();
            guard.auth_login_failures.remove(&email);
        }

        let target_tid = req
            .tenant_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&acct.primary_tenant_id)
            .to_string();

        let now_dt = Utc::now();
        let now = now_dt.to_rfc3339();
        let expires_at = (now_dt + Duration::hours(24)).to_rfc3339();
        let bearer_token = random_session_token("gx_sess_");
        let token_hash = sha256_hex(bearer_token.as_bytes());
        let token_id = format!("sess_{}", &Uuid::new_v4().simple().to_string()[..16]);

        let mut guard = self.state.write();
        let tenant = guard
            .platform_tenants
            .get(&target_tid)
            .filter(|t| {
                t.owner_account_id == acct.account_id
                    && TenantLifecycleStatus::parse(&t.status)
                        .unwrap_or_default()
                        .is_executable()
            })
            .cloned()
            .ok_or_else(|| {
                if guard
                    .platform_tenants
                    .get(&target_tid)
                    .is_some_and(|t| t.owner_account_id == acct.account_id)
                {
                    FabricError::Forbidden("tenant is suspended or restricted".to_string())
                } else {
                    FabricError::Forbidden(
                        "account does not have an active workspace membership for this tenant"
                            .to_string(),
                    )
                }
            })?;
        let plan_tier = guard
            .tier_assignments
            .get(&tenant.tenant_id)
            .map(|a| a.tier)
            .unwrap_or(tenant.plan_tier);

        let token = PlatformApiTokenRecord {
            token_hash,
            token_id: token_id.clone(),
            tenant_id: tenant.tenant_id.clone(),
            account_id: Some(acct.account_id.clone()),
            role_id: "tenant_owner".to_string(),
            label: "interactive-session".to_string(),
            scopes_override: None,
            application_id: None,
            tenant_application_id: None,
            expires_at: Some(expires_at.clone()),
            revoked_at: None,
            created_at: now.clone(),
        };
        let permissions = effective_permissions_for_record(&token);
        let audit = PlatformAuditRecord {
            event_id: format!("aud_{}", Uuid::new_v4().simple()),
            tenant_id: tenant.tenant_id.clone(),
            application_id: None,
            tenant_application_id: None,
            actor_account_id: Some(acct.account_id.clone()),
            actor_role_id: "tenant_owner".to_string(),
            action: "auth.login".to_string(),
            target_type: "session".to_string(),
            target_id: Some(token_id.clone()),
            outcome: "allowed".to_string(),
            reason: None,
            created_at: now,
        };

        let tok_entry = LedgerWalEntry::UpsertPlatformToken { token };
        Self::apply_wal_entry(&mut guard, tok_entry.clone());
        self.append_wal_locked(&tok_entry, &mut guard);
        let audit_entry = LedgerWalEntry::AppendPlatformAudit { record: audit };
        Self::apply_wal_entry(&mut guard, audit_entry.clone());
        self.append_wal_locked(&audit_entry, &mut guard);

        Ok(PlatformAuthSessionResponse {
            account_id: acct.account_id,
            email: acct.email,
            display_name: acct.display_name,
            tenant_id: tenant.tenant_id,
            tenant_name: tenant.name,
            tenant_slug: tenant.slug,
            plan_tier,
            role_id: "tenant_owner".to_string(),
            permissions,
            token_id,
            bearer_token,
            expires_at: Some(expires_at),
        })
    }

    /// Resolves a bearer token into an RBAC-scoped `PlatformAuthPrincipal`.
    pub fn authenticate_principal(
        &self,
        token: &str,
    ) -> Result<PlatformAuthPrincipal, FabricError> {
        let trimmed = token.trim();
        if trimmed.is_empty() || trimmed.starts_with("cusr_") || trimmed.starts_with("cadm_") {
            return Err(FabricError::Unauthorized);
        }
        let raw_hash = sha256_hex(trimmed.as_bytes());
        let hashed_key = format!("sha256:{raw_hash}");
        let now = Utc::now();

        let guard = self.state.read();
        if let Some(rec) = guard.platform_api_tokens.get(&raw_hash) {
            if rec.revoked_at.is_some() || is_token_expired(rec.expires_at.as_deref(), now) {
                return Err(FabricError::Unauthorized);
            }
            if let Some(tenant) = guard.platform_tenants.get(&rec.tenant_id) {
                if !TenantLifecycleStatus::parse(&tenant.status)
                    .unwrap_or_default()
                    .is_executable()
                {
                    return Err(FabricError::Forbidden(
                        "tenant is suspended or restricted".to_string(),
                    ));
                }
            }
            let (email, display_name) = if let Some(ref aid) = rec.account_id {
                let acct = guard
                    .platform_accounts
                    .get(aid)
                    .ok_or(FabricError::Unauthorized)?;
                if acct.status != "active" {
                    return Err(FabricError::Unauthorized);
                }
                (Some(acct.email.clone()), Some(acct.display_name.clone()))
            } else {
                (None, None)
            };
            let plan_tier = guard
                .tier_assignments
                .get(&rec.tenant_id)
                .map(|a| a.tier)
                .or_else(|| {
                    guard
                        .platform_tenants
                        .get(&rec.tenant_id)
                        .map(|t| t.plan_tier)
                })
                .unwrap_or_default();
            return Ok(PlatformAuthPrincipal {
                tenant_id: rec.tenant_id.clone(),
                account_id: rec.account_id.clone(),
                email,
                display_name,
                role_id: rec.role_id.clone(),
                permissions: effective_permissions_for_record(rec),
                plan_tier,
                token_id: Some(rec.token_id.clone()),
                application_id: rec.application_id.clone(),
                tenant_application_id: rec.tenant_application_id.clone(),
            });
        }

        let legacy_tid = guard
            .tenant_tokens
            .iter()
            .find(|(stored, _)| {
                if stored.starts_with("sha256:") {
                    constant_time_eq(stored.as_bytes(), hashed_key.as_bytes())
                } else {
                    constant_time_eq(stored.as_bytes(), trimmed.as_bytes())
                }
            })
            .map(|(_, tid)| tid.clone())
            .ok_or(FabricError::Unauthorized)?;

        if let Some(tenant) = guard.platform_tenants.get(&legacy_tid) {
            if !TenantLifecycleStatus::parse(&tenant.status)
                .unwrap_or_default()
                .is_executable()
            {
                return Err(FabricError::Forbidden(
                    "tenant is suspended or restricted".to_string(),
                ));
            }
        }

        let plan_tier = guard
            .tier_assignments
            .get(&legacy_tid)
            .map(|a| a.tier)
            .unwrap_or_default();
        Ok(PlatformAuthPrincipal {
            tenant_id: legacy_tid,
            account_id: None,
            email: None,
            display_name: None,
            role_id: "tenant_owner".to_string(),
            permissions: permissions_for_platform_role("tenant_owner").unwrap_or_default(),
            plan_tier,
            token_id: None,
            application_id: None,
            tenant_application_id: None,
        })
    }

    pub fn logout_platform_token(&self, token: &str) -> Result<(), FabricError> {
        let raw_hash = sha256_hex(token.trim().as_bytes());
        let now = Utc::now().to_rfc3339();
        let mut guard = self.state.write();
        let Some(rec) = guard.platform_api_tokens.get(&raw_hash).cloned() else {
            return Ok(());
        };
        let entry = LedgerWalEntry::RevokePlatformToken {
            token_hash: raw_hash,
            revoked_at: now.clone(),
        };
        Self::apply_wal_entry(&mut guard, entry.clone());
        self.append_wal_locked(&entry, &mut guard);
        let audit = PlatformAuditRecord {
            event_id: format!("aud_{}", Uuid::new_v4().simple()),
            tenant_id: rec.tenant_id,
            application_id: rec.application_id,
            tenant_application_id: rec.tenant_application_id,
            actor_account_id: rec.account_id,
            actor_role_id: rec.role_id,
            action: "auth.logout".to_string(),
            target_type: "session".to_string(),
            target_id: Some(rec.token_id),
            outcome: "allowed".to_string(),
            reason: None,
            created_at: now,
        };
        let a_entry = LedgerWalEntry::AppendPlatformAudit { record: audit };
        Self::apply_wal_entry(&mut guard, a_entry.clone());
        self.append_wal_locked(&a_entry, &mut guard);
        Ok(())
    }

    pub fn issue_scoped_token(
        &self,
        principal: &PlatformAuthPrincipal,
        req: CreateScopedTokenRequest,
    ) -> Result<IssuedScopedTokenResponse, FabricError> {
        let label = req.label.trim().to_string();
        if label.is_empty() || label.len() > 80 {
            return Err(FabricError::BadRequest(
                "token label must be between 1 and 80 characters".to_string(),
            ));
        }
        let role_id = req.role_id.trim().to_string();
        let Some(role_perms) = permissions_for_platform_role(&role_id) else {
            return Err(FabricError::BadRequest(format!(
                "unknown RBAC role '{role_id}'"
            )));
        };
        if role_id == "tenant_owner" && principal.role_id != "tenant_owner" {
            return Err(FabricError::Forbidden(
                "only tenant_owner can issue tenant_owner API tokens".to_string(),
            ));
        }
        let effective_perms = match &req.scopes_override {
            Some(overrides) => {
                for scope in overrides {
                    if !ALL_PLATFORM_PERMISSIONS.contains(&scope.as_str()) {
                        return Err(FabricError::BadRequest(format!(
                            "unknown permission scope '{scope}'"
                        )));
                    }
                }
                let filtered: Vec<String> = role_perms
                    .into_iter()
                    .filter(|p| overrides.iter().any(|o| o == p))
                    .collect();
                if filtered.is_empty() {
                    return Err(FabricError::BadRequest(
                        "scopes_override produced an empty permission set".to_string(),
                    ));
                }
                filtered
            }
            None => role_perms,
        };
        if effective_perms
            .iter()
            .any(|p| !principal.permissions.contains(p))
        {
            return Err(FabricError::Forbidden(
                "cannot issue a token with permissions exceeding caller scope".to_string(),
            ));
        }

        let requested_app = match req
            .application_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => Some(ApplicationId::parse(raw)?.as_str().to_string()),
            None => None,
        };
        let requested_inst = match req
            .tenant_application_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => Some(TenantApplicationId::parse(raw)?.as_str().to_string()),
            None => None,
        };
        if let Some(ref pinned_app) = principal.application_id {
            if requested_app.as_deref().is_some_and(|a| a != pinned_app) {
                return Err(FabricError::Forbidden(
                    "cannot issue a token for a different application boundary than caller token"
                        .to_string(),
                ));
            }
        }
        if let Some(ref pinned_inst) = principal.tenant_application_id {
            if requested_inst.as_deref().is_some_and(|i| i != pinned_inst) {
                return Err(FabricError::Forbidden(
                    "cannot issue a token for a different installation boundary than caller token"
                        .to_string(),
                ));
            }
        }
        let bound_app = requested_app.or_else(|| principal.application_id.clone());
        let bound_inst = requested_inst.or_else(|| principal.tenant_application_id.clone());

        let now_dt = Utc::now();
        let now = now_dt.to_rfc3339();
        let expires_at = req
            .expires_in_hours
            .map(|h| (now_dt + Duration::hours(h.clamp(1, 8_760) as i64)).to_rfc3339());
        let bearer_token = random_session_token("gx_tok_");
        let token_hash = sha256_hex(bearer_token.as_bytes());
        let token_id = format!("tok_{}", &Uuid::new_v4().simple().to_string()[..16]);

        let rec = PlatformApiTokenRecord {
            token_hash,
            token_id: token_id.clone(),
            tenant_id: principal.tenant_id.clone(),
            account_id: principal.account_id.clone(),
            role_id: role_id.clone(),
            label: label.clone(),
            scopes_override: req.scopes_override,
            application_id: bound_app.clone(),
            tenant_application_id: bound_inst.clone(),
            expires_at: expires_at.clone(),
            revoked_at: None,
            created_at: now.clone(),
        };
        let audit = PlatformAuditRecord {
            event_id: format!("aud_{}", Uuid::new_v4().simple()),
            tenant_id: principal.tenant_id.clone(),
            application_id: bound_app.clone(),
            tenant_application_id: bound_inst.clone(),
            actor_account_id: principal.account_id.clone(),
            actor_role_id: principal.role_id.clone(),
            action: "tokens:write".to_string(),
            target_type: "api_token".to_string(),
            target_id: Some(token_id.clone()),
            outcome: "allowed".to_string(),
            reason: Some(format!("issued role={role_id}")),
            created_at: now.clone(),
        };

        let mut guard = self.state.write();
        let t_entry = LedgerWalEntry::UpsertPlatformToken { token: rec };
        Self::apply_wal_entry(&mut guard, t_entry.clone());
        self.append_wal_locked(&t_entry, &mut guard);
        let a_entry = LedgerWalEntry::AppendPlatformAudit { record: audit };
        Self::apply_wal_entry(&mut guard, a_entry.clone());
        self.append_wal_locked(&a_entry, &mut guard);

        Ok(IssuedScopedTokenResponse {
            token_id,
            tenant_id: principal.tenant_id.clone(),
            account_id: principal.account_id.clone(),
            role_id,
            label,
            permissions: effective_perms,
            application_id: bound_app,
            tenant_application_id: bound_inst,
            bearer_token,
            expires_at,
            created_at: now,
        })
    }

    pub fn list_scoped_tokens(&self, tenant_id: &str) -> Vec<ScopedTokenSummary> {
        let guard = self.state.read();
        let mut items: Vec<ScopedTokenSummary> = guard
            .platform_api_tokens
            .values()
            .filter(|t| t.tenant_id == tenant_id)
            .map(|t| ScopedTokenSummary {
                token_id: t.token_id.clone(),
                tenant_id: t.tenant_id.clone(),
                account_id: t.account_id.clone(),
                role_id: t.role_id.clone(),
                label: t.label.clone(),
                permissions: effective_permissions_for_record(t),
                application_id: t.application_id.clone(),
                tenant_application_id: t.tenant_application_id.clone(),
                expires_at: t.expires_at.clone(),
                revoked_at: t.revoked_at.clone(),
                created_at: t.created_at.clone(),
            })
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        items
    }

    pub fn revoke_scoped_token(
        &self,
        principal: &PlatformAuthPrincipal,
        token_id: &str,
    ) -> Result<(), FabricError> {
        let trimmed = token_id.trim();
        if trimmed.is_empty() {
            return Err(FabricError::BadRequest("token_id is required".to_string()));
        }
        let now = Utc::now().to_rfc3339();
        let mut guard = self.state.write();
        let target_hash = guard
            .platform_api_tokens
            .values()
            .find(|t| t.token_id == trimmed && t.tenant_id == principal.tenant_id)
            .filter(|t| t.revoked_at.is_none())
            .map(|t| t.token_hash.clone())
            .ok_or_else(|| {
                FabricError::NotFound("API token not found or already revoked".to_string())
            })?;

        let entry = LedgerWalEntry::RevokePlatformToken {
            token_hash: target_hash,
            revoked_at: now.clone(),
        };
        Self::apply_wal_entry(&mut guard, entry.clone());
        self.append_wal_locked(&entry, &mut guard);
        let audit = PlatformAuditRecord {
            event_id: format!("aud_{}", Uuid::new_v4().simple()),
            tenant_id: principal.tenant_id.clone(),
            application_id: principal.application_id.clone(),
            tenant_application_id: principal.tenant_application_id.clone(),
            actor_account_id: principal.account_id.clone(),
            actor_role_id: principal.role_id.clone(),
            action: "tokens:write".to_string(),
            target_type: "api_token".to_string(),
            target_id: Some(trimmed.to_string()),
            outcome: "allowed".to_string(),
            reason: Some("revoked_at_origin".to_string()),
            created_at: now,
        };
        let a_entry = LedgerWalEntry::AppendPlatformAudit { record: audit };
        Self::apply_wal_entry(&mut guard, a_entry.clone());
        self.append_wal_locked(&a_entry, &mut guard);
        Ok(())
    }

    pub fn record_platform_auth_audit(
        &self,
        principal: &PlatformAuthPrincipal,
        action: &str,
        target_type: &str,
        target_id: Option<String>,
        outcome: &str,
        reason: Option<String>,
    ) {
        let record = PlatformAuditRecord {
            event_id: format!("aud_{}", Uuid::new_v4().simple()),
            tenant_id: principal.tenant_id.clone(),
            application_id: principal.application_id.clone(),
            tenant_application_id: principal.tenant_application_id.clone(),
            actor_account_id: principal.account_id.clone(),
            actor_role_id: principal.role_id.clone(),
            action: action.to_string(),
            target_type: target_type.to_string(),
            target_id,
            outcome: outcome.to_string(),
            reason,
            created_at: Utc::now().to_rfc3339(),
        };
        let mut guard = self.state.write();
        let entry = LedgerWalEntry::AppendPlatformAudit { record };
        Self::apply_wal_entry(&mut guard, entry.clone());
        self.append_wal_locked(&entry, &mut guard);
    }

    pub fn list_platform_auth_audit(&self, tenant_id: &str) -> Vec<PlatformAuditRecord> {
        let guard = self.state.read();
        let mut records: Vec<PlatformAuditRecord> = guard
            .platform_audit_log
            .iter()
            .filter(|r| r.tenant_id == tenant_id)
            .cloned()
            .collect();
        records.reverse();
        records.truncate(100);
        records
    }
}
