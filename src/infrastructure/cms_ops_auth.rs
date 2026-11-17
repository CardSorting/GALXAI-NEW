// [LAYER: INFRASTRUCTURE]
//! Authentication, brute-force lockout, password rotation, and RBAC handlers for `CmsOpsStore`.

use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::domain::types::{
    authorize_role_change, authorize_staff, normalize_email, permissions_for_role,
    sync_customer_profile_on_role_change, validate_display_name, AccountKind, AuditOutcome,
    AuthSessionView, ChangePasswordRequest, CmsCustomer, CmsPermission, CmsRole, FabricError,
    LoginPortalRequest, OpsSiteState, PortalSession, PortalUser, RegisterPortalUserRequest,
    RevokeUserSessionsResponse, UpdateUserRoleRequest, UserStatus,
};
use crate::infrastructure::cms_ops::CmsOpsStore;
use crate::plumbing::crypto::{
    constant_time_dummy_verify, constant_time_eq, hash_password_salted, needs_password_rehash,
    random_session_token, sha256_hex, verify_password_salted,
};

const SESSION_TTL_HOURS: i64 = 24 * 7;
const MAX_LOGIN_FAILURES: u32 = 5;
const LOGIN_LOCKOUT_SECS: i64 = 300;
const MAX_LOGIN_FAILURE_ENTRIES: usize = 1_000;
const MAX_SESSIONS_PER_USER: usize = 16;
const MAX_SITE_SESSIONS: usize = 1_024;

impl CmsOpsStore {
    pub(crate) fn issue_session(state: &mut OpsSiteState, user: &PortalUser) -> AuthSessionView {
        let now = Utc::now();
        let prefix = if user.role.is_staff() {
            "cadm_"
        } else {
            "cusr_"
        };
        let raw_token = random_session_token(prefix);
        let token_hash = sha256_hex(raw_token.as_bytes());
        let expires_at = now + Duration::hours(SESSION_TTL_HOURS);
        state.sessions.retain(|s| !s.revoked && s.expires_at > now);

        // Enforce per-user concurrent session cap so one noisy account never evicts others.
        let mut user_idxs: Vec<usize> = state
            .sessions
            .iter()
            .enumerate()
            .filter(|(_, s)| s.user_id == user.user_id)
            .map(|(i, _)| i)
            .collect();
        while user_idxs.len() >= MAX_SESSIONS_PER_USER {
            let oldest = user_idxs.remove(0);
            state.sessions.remove(oldest);
            for i in &mut user_idxs {
                if *i > oldest {
                    *i -= 1;
                }
            }
        }
        // Reserve 128 staff slots inside MAX_SITE_SESSIONS so public customer floods cannot evict staff admins.
        const RESERVED_STAFF_SLOTS: usize = 128;
        if user.account_kind == AccountKind::Customer {
            let customer_cap = MAX_SITE_SESSIONS.saturating_sub(RESERVED_STAFF_SLOTS);
            loop {
                let customer_count = state
                    .sessions
                    .iter()
                    .filter(|s| s.account_kind == AccountKind::Customer)
                    .count();
                if customer_count < customer_cap {
                    break;
                }
                if let Some(victim) = state
                    .sessions
                    .iter()
                    .position(|s| s.account_kind == AccountKind::Customer)
                {
                    state.sessions.remove(victim);
                } else {
                    break;
                }
            }
        } else {
            while state.sessions.len() >= MAX_SITE_SESSIONS {
                if let Some(victim) = state
                    .sessions
                    .iter()
                    .position(|s| s.account_kind == AccountKind::Customer)
                    .or(Some(0))
                {
                    state.sessions.remove(victim);
                }
            }
        }
        state.sessions.push(PortalSession {
            session_id: format!("sess_{}", Uuid::new_v4().simple()),
            token_hash,
            user_id: user.user_id.clone(),
            account_kind: user.account_kind,
            role: user.role,
            expires_at,
            revoked: false,
            created_at: now,
        });
        let perms = permissions_for_role(user.role)
            .iter()
            .map(|p| p.as_str().to_string())
            .collect();
        AuthSessionView {
            token: raw_token,
            user: user.clone(),
            permissions: perms,
            expires_at,
        }
    }

    pub(crate) fn record_login_failure(state: &mut OpsSiteState, email: &str) {
        let now = Utc::now();
        // Prune expired lockouts so legitimate active locks are preserved.
        state
            .login_failures
            .retain(|_, v| v.locked_until.is_none_or(|t| t > now));
        if state.login_failures.len() >= MAX_LOGIN_FAILURE_ENTRIES
            && !state.login_failures.contains_key(email)
        {
            // Never evict an active locked entry when an unlocked low-count entry exists.
            if let Some(evict_key) = state
                .login_failures
                .iter()
                .filter(|(_, v)| v.locked_until.is_none())
                .min_by_key(|(_, v)| v.count)
                .map(|(k, _)| k.clone())
            {
                state.login_failures.remove(&evict_key);
            } else {
                // Table is saturated exclusively with active locked accounts; do not evict locks.
                return;
            }
        }
        let entry = state.login_failures.entry(email.to_string()).or_default();
        if entry.locked_until.is_some_and(|t| t <= now) {
            entry.count = 0;
            entry.locked_until = None;
        }
        entry.count = entry.count.saturating_add(1);
        if entry.count >= MAX_LOGIN_FAILURES {
            entry.locked_until = Some(now + Duration::seconds(LOGIN_LOCKOUT_SECS));
        }
    }

    pub(crate) fn register_impl(
        &self,
        slug: &str,
        app_id: &str,
        req: RegisterPortalUserRequest,
        actor_token: Option<&str>,
        is_tenant_owner: bool,
    ) -> Result<AuthSessionView, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(format!("ops lock poisoned: {p}")))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id);
        let email = normalize_email(&req.email)?;
        if !is_tenant_owner && actor_token.is_none() && email.ends_with("@galxai.local") {
            return Err(FabricError::Forbidden(
                "public registration cannot use reserved system domain '@galxai.local'".to_string(),
            ));
        }
        let display_name = validate_display_name(&req.display_name)?;
        if state.users.iter().any(|u| u.email == email) {
            return Err(FabricError::Conflict(format!(
                "user with email '{email}' already exists on site '{slug}'"
            )));
        }

        let desired_role = req.role.unwrap_or(CmsRole::CustomerStandard);
        let mut creator: Option<PortalUser> = None;

        // Public self-registration is strictly locked to CustomerStandard; elevated roles
        // (including CustomerVip and all Staff roles) require tenant owner or admin RBAC.
        if desired_role != CmsRole::CustomerStandard && !is_tenant_owner {
            let tok = actor_token.ok_or_else(|| {
                Self::push_audit(
                    &mut state,
                    None,
                    "auth.register_elevated",
                    "user",
                    Some(&email),
                    AuditOutcome::Denied,
                    Some(format!("public registration rejected for role={}", desired_role.label())),
                );
                let _ = self.save_state(slug, state.clone());
                FabricError::Forbidden(
                    "public registration can only create standard customer accounts; elevated or staff roles require an authorized admin".to_string(),
                )
            })?;
            let actor = Self::resolve_session_user(&state, tok)?;
            if let Err(err) = authorize_staff(&actor, CmsPermission::UsersWrite)
                .and_then(|_| authorize_staff(&actor, CmsPermission::RolesAssign))
            {
                Self::push_audit(
                    &mut state,
                    Some(&actor),
                    "auth.register_elevated",
                    "user",
                    Some(&email),
                    AuditOutcome::Denied,
                    Some(err.to_string()),
                );
                let _ = self.save_state(slug, state.clone());
                return Err(err);
            }
            if desired_role == CmsRole::SiteOwner && actor.role != CmsRole::SiteOwner {
                return Err(FabricError::Forbidden(
                    "only a Site Owner may create another Site Owner".to_string(),
                ));
            }
            creator = Some(actor);
        }

        let password_hash = hash_password_salted(&req.password)
            .map_err(|e| FabricError::BadRequest(e.to_string()))?;
        let now = Utc::now();
        let user_id = format!("usr_{}", Uuid::new_v4().simple());

        let customer_id = if !desired_role.is_staff() {
            let cid = if let Some(existing) = state
                .customers
                .iter_mut()
                .find(|c| c.user_id.is_none() && c.email == email)
            {
                existing.user_id = Some(user_id.clone());
                existing.updated_at = now;
                existing.customer_id.clone()
            } else {
                let new_cid = format!("cust_{}", Uuid::new_v4().simple());
                state.customers.push(CmsCustomer {
                    customer_id: new_cid.clone(),
                    user_id: Some(user_id.clone()),
                    email: email.clone(),
                    name: display_name.clone(),
                    segment: if desired_role == CmsRole::CustomerVip {
                        "VIP".to_string()
                    } else {
                        "Standard".to_string()
                    },
                    status: "active".to_string(),
                    addresses: Vec::new(),
                    internal_notes: Vec::new(),
                    created_at: now,
                    updated_at: now,
                });
                new_cid
            };
            Some(cid)
        } else {
            None
        };

        let team = req
            .team
            .map(|t| {
                t.trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(80)
                    .collect::<String>()
            })
            .filter(|t| !t.is_empty());

        let user = PortalUser {
            user_id: user_id.clone(),
            email: email.clone(),
            display_name,
            account_kind: desired_role.account_kind(),
            role: desired_role,
            status: UserStatus::Active,
            team,
            customer_id,
            created_at: now,
            last_login_at: Some(now),
        };
        state.password_hashes.insert(user_id.clone(), password_hash);
        state.users.push(user.clone());
        let session = Self::issue_session(&mut state, &user);
        Self::push_audit(
            &mut state,
            creator.as_ref().or(Some(&user)),
            if desired_role.is_staff() {
                "users.create_staff"
            } else {
                "auth.register_customer"
            },
            "user",
            Some(&user_id),
            AuditOutcome::Allowed,
            Some(format!("role={}", desired_role.label())),
        );
        self.save_state(slug, state)?;
        Ok(session)
    }

    pub(crate) fn login_impl(
        &self,
        slug: &str,
        app_id: &str,
        req: LoginPortalRequest,
    ) -> Result<AuthSessionView, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(format!("ops lock poisoned: {p}")))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id);
        let email = normalize_email(&req.email)?;
        let now = Utc::now();

        if let Some(fail) = state.login_failures.get(&email) {
            if let Some(until) = fail.locked_until {
                if until > now {
                    return Err(FabricError::QuotaExceeded {
                        scope: "auth_login".to_string(),
                        detail: "too many failed sign-in attempts; retry in 5 minutes".to_string(),
                    });
                }
            }
        }

        let Some(idx) = state.users.iter().position(|u| u.email == email) else {
            constant_time_dummy_verify(&req.password);
            // Unknown-email sprays do not consume tracked user lockout slots.
            Self::push_audit(
                &mut state,
                None,
                "auth.login",
                "user",
                Some(&email),
                AuditOutcome::Denied,
                Some("unknown email".to_string()),
            );
            let _ = self.save_state(slug, state);
            return Err(FabricError::Unauthorized);
        };

        if state.users[idx].status != UserStatus::Active {
            constant_time_dummy_verify(&req.password);
            return Err(FabricError::Forbidden("account is suspended".to_string()));
        }

        let uid = state.users[idx].user_id.clone();
        let stored_hash = state.password_hashes.get(&uid).cloned().unwrap_or_default();
        if !verify_password_salted(&req.password, &stored_hash) {
            Self::record_login_failure(&mut state, &email);
            let u = state.users[idx].clone();
            Self::push_audit(
                &mut state,
                Some(&u),
                "auth.login",
                "user",
                Some(&u.user_id),
                AuditOutcome::Denied,
                Some("invalid password".to_string()),
            );
            let _ = self.save_state(slug, state);
            return Err(FabricError::Unauthorized);
        }

        if req.required_portal.as_deref() == Some("admin") && !state.users[idx].role.is_staff() {
            let u = state.users[idx].clone();
            Self::push_audit(
                &mut state,
                Some(&u),
                "auth.login_admin_portal",
                "user",
                Some(&u.user_id),
                AuditOutcome::Denied,
                Some("customer user blocked from admin portal".to_string()),
            );
            let _ = self.save_state(slug, state);
            return Err(FabricError::Forbidden(
                "customer accounts cannot sign in to the Staff Admin Portal".to_string(),
            ));
        }

        if needs_password_rehash(&stored_hash) {
            if let Ok(upgraded) = hash_password_salted(&req.password) {
                state.password_hashes.insert(uid, upgraded);
            }
        }

        state.login_failures.remove(&email);
        state.users[idx].last_login_at = Some(now);
        let user = state.users[idx].clone();
        let session = Self::issue_session(&mut state, &user);
        Self::push_audit(
            &mut state,
            Some(&user),
            "auth.login",
            "user",
            Some(&user.user_id),
            AuditOutcome::Allowed,
            Some(format!("kind={:?}", user.account_kind)),
        );
        self.save_state(slug, state)?;
        Ok(session)
    }

    pub(crate) fn owner_sso_impl(
        &self,
        slug: &str,
        app_id: &str,
        tenant_id: &str,
        display_name: &str,
    ) -> Result<AuthSessionView, FabricError> {
        let clean_tid = tenant_id.trim().to_ascii_lowercase();
        if clean_tid.is_empty() {
            return Err(FabricError::BadRequest(
                "tenant_id is required for owner SSO".to_string(),
            ));
        }
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(format!("ops lock poisoned: {p}")))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, app_id);
        let owner_email = format!("owner+{clean_tid}@galxai.local");
        let clean_name =
            validate_display_name(display_name).unwrap_or_else(|_| "Site Owner".to_string());
        let now = Utc::now();
        let idx = if let Some(i) = state.users.iter().position(|u| {
            u.email == owner_email
                && u.account_kind == AccountKind::Staff
                && u.role == CmsRole::SiteOwner
                && u.user_id.starts_with("usr_owner_")
        }) {
            state.users[i].last_login_at = Some(now);
            state.users[i].status = UserStatus::Active;
            i
        } else {
            let unique_email = if state.users.iter().any(|u| u.email == owner_email) {
                format!(
                    "owner+sso_{}_{}@galxai.local",
                    clean_tid,
                    &Uuid::new_v4().simple().to_string()[..8]
                )
            } else {
                owner_email
            };
            let pwd = random_session_token("sso_");
            let password_hash = hash_password_salted(&pwd).unwrap_or_default();
            let uid = format!("usr_owner_{}", Uuid::new_v4().simple());
            state.password_hashes.insert(uid.clone(), password_hash);
            state.users.push(PortalUser {
                user_id: uid,
                email: unique_email,
                display_name: clean_name,
                account_kind: AccountKind::Staff,
                role: CmsRole::SiteOwner,
                status: UserStatus::Active,
                team: Some("Executive Office".to_string()),
                customer_id: None,
                created_at: now,
                last_login_at: Some(now),
            });
            state.users.len() - 1
        };
        let user = state.users[idx].clone();
        let session = Self::issue_session(&mut state, &user);
        Self::push_audit(
            &mut state,
            Some(&user),
            "auth.owner_sso",
            "user",
            Some(&user.user_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)?;
        Ok(session)
    }

    pub(crate) fn logout_user_impl(&self, slug: &str, token: &str) -> Result<(), FabricError> {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(p.to_string()))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, "");
        let hash = sha256_hex(trimmed.as_bytes());
        let mut actor: Option<PortalUser> = None;
        for sess in &mut state.sessions {
            if constant_time_eq(sess.token_hash.as_bytes(), hash.as_bytes()) && !sess.revoked {
                sess.revoked = true;
                actor = state
                    .users
                    .iter()
                    .find(|u| u.user_id == sess.user_id)
                    .cloned();
            }
        }
        if actor.is_some() {
            Self::push_audit(
                &mut state,
                actor.as_ref(),
                "auth.logout",
                "session",
                actor.as_ref().map(|u| u.user_id.as_str()),
                AuditOutcome::Allowed,
                None,
            );
        }
        state.sessions.retain(|s| !s.revoked);
        self.save_state(slug, state)
    }

    pub(crate) fn get_auth_me_impl(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<AuthSessionView, FabricError> {
        let state = self.load_for_read(slug, "")?;
        let (sess, user) = Self::resolve_session(&state, token)?;
        let perms = permissions_for_role(user.role)
            .iter()
            .map(|p| p.as_str().to_string())
            .collect();
        Ok(AuthSessionView {
            token: token.to_string(),
            user,
            permissions: perms,
            expires_at: sess.expires_at,
        })
    }

    pub(crate) fn list_users_impl(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<Vec<PortalUser>, FabricError> {
        let state = self.load_for_read(slug, "")?;
        match Self::resolve_session_user(&state, token) {
            Ok(actor) if authorize_staff(&actor, CmsPermission::UsersRead).is_ok() => {
                Ok(state.users.clone())
            }
            _ => {
                let site_lock = self.site_lock(slug);
                let _guard = site_lock
                    .lock()
                    .map_err(|p| FabricError::Internal(p.to_string()))?;
                let mut w_state = self.load_for_write(slug, "");
                let _actor = self.authorize_and_audit(
                    slug,
                    &mut w_state,
                    token,
                    "users.list",
                    "user",
                    None,
                    CmsPermission::UsersRead,
                )?;
                Ok(w_state.users)
            }
        }
    }

    pub(crate) fn update_user_role_impl(
        &self,
        slug: &str,
        token: &str,
        target_user_id: &str,
        req: UpdateUserRoleRequest,
    ) -> Result<PortalUser, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(format!("ops lock poisoned: {p}")))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, "");
        let actor = Self::resolve_session_user(&state, token)?;
        let Some(idx) = state.users.iter().position(|u| u.user_id == target_user_id) else {
            return Err(FabricError::NotFound(format!(
                "user '{target_user_id}' not found"
            )));
        };
        let target = state.users[idx].clone();
        let new_role = req.role.unwrap_or(target.role);

        if let Err(err) = authorize_role_change(&actor, &target, new_role) {
            Self::push_audit(
                &mut state,
                Some(&actor),
                "rbac.update_role",
                "user",
                Some(target_user_id),
                AuditOutcome::Denied,
                Some(err.to_string()),
            );
            let _ = self.save_state(slug, state);
            return Err(err);
        }

        if actor.user_id == target_user_id
            && req
                .status
                .as_ref()
                .is_some_and(|st| *st != UserStatus::Active)
        {
            return Err(FabricError::Conflict(
                "administrators cannot suspend their own account".to_string(),
            ));
        }

        if target.role == CmsRole::SiteOwner
            && (new_role != CmsRole::SiteOwner
                || req
                    .status
                    .as_ref()
                    .is_some_and(|st| *st != UserStatus::Active))
        {
            let active_owners = state
                .users
                .iter()
                .filter(|u| u.role == CmsRole::SiteOwner && u.status == UserStatus::Active)
                .count();
            if active_owners <= 1 {
                return Err(FabricError::Conflict(
                    "cannot remove or suspend the last active Site Owner".to_string(),
                ));
            }
        }

        state.users[idx].role = new_role;
        state.users[idx].account_kind = new_role.account_kind();
        if let Some(status) = req.status {
            state.users[idx].status = status;
        }
        if let Some(team) = req.team {
            state.users[idx].team = Some(team.trim().to_string()).filter(|s| !s.is_empty());
        }
        let mut updated_user = state.users[idx].clone();
        sync_customer_profile_on_role_change(
            &mut state.customers,
            &mut updated_user,
            new_role,
            Utc::now(),
        );
        state.users[idx] = updated_user;
        state.sessions.retain(|s| s.user_id != target_user_id);
        let updated = state.users[idx].clone();
        Self::push_audit(
            &mut state,
            Some(&actor),
            "rbac.update_role",
            "user",
            Some(target_user_id),
            AuditOutcome::Allowed,
            Some(format!("new_role={}", new_role.label())),
        );
        self.save_state(slug, state)?;
        Ok(updated)
    }

    pub(crate) fn change_password_impl(
        &self,
        slug: &str,
        token: &str,
        req: ChangePasswordRequest,
    ) -> Result<(), FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(format!("ops lock poisoned: {p}")))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, "");
        let (sess, actor) = Self::resolve_session(&state, token)?;
        let current_hash = sess.token_hash.clone();
        let stored_hash = state
            .password_hashes
            .get(&actor.user_id)
            .map(String::as_str)
            .unwrap_or("");
        if !verify_password_salted(&req.current_password, stored_hash) {
            Self::push_audit(
                &mut state,
                Some(&actor),
                "auth.change_password",
                "user",
                Some(&actor.user_id),
                AuditOutcome::Denied,
                Some("current password mismatch".to_string()),
            );
            let _ = self.save_state(slug, state);
            return Err(FabricError::Unauthorized);
        }
        let next_hash = hash_password_salted(&req.new_password)
            .map_err(|e| FabricError::BadRequest(e.to_string()))?;
        state
            .password_hashes
            .insert(actor.user_id.clone(), next_hash);
        // Revoke all OTHER sessions belonging to this user on credential rotation.
        state.sessions.retain(|s| {
            s.user_id != actor.user_id
                || constant_time_eq(s.token_hash.as_bytes(), current_hash.as_bytes())
        });
        Self::push_audit(
            &mut state,
            Some(&actor),
            "auth.change_password",
            "user",
            Some(&actor.user_id),
            AuditOutcome::Allowed,
            None,
        );
        self.save_state(slug, state)
    }

    pub(crate) fn revoke_user_sessions_impl(
        &self,
        slug: &str,
        token: &str,
        target_user_id: &str,
    ) -> Result<RevokeUserSessionsResponse, FabricError> {
        let site_lock = self.site_lock(slug);
        let _guard = site_lock
            .lock()
            .map_err(|p| FabricError::Internal(format!("ops lock poisoned: {p}")))?;
        let _dist = self.lock_distributed_peers(slug)?;
        let mut state = self.load_for_write(slug, "");
        let (sess, actor) = Self::resolve_session(&state, token)?;
        let current_hash = sess.token_hash.clone();
        let Some(target) = state
            .users
            .iter()
            .find(|u| u.user_id == target_user_id)
            .cloned()
        else {
            return Err(FabricError::NotFound(format!(
                "user '{target_user_id}' not found"
            )));
        };
        if actor.user_id != target_user_id {
            if let Err(err) = authorize_staff(&actor, CmsPermission::UsersWrite) {
                Self::push_audit(
                    &mut state,
                    Some(&actor),
                    "auth.revoke_sessions",
                    "user",
                    Some(target_user_id),
                    AuditOutcome::Denied,
                    Some(err.to_string()),
                );
                let _ = self.save_state(slug, state);
                return Err(err);
            }
            if target.role == CmsRole::SiteOwner && actor.role != CmsRole::SiteOwner {
                return Err(FabricError::Forbidden(
                    "only a Site Owner may revoke another Site Owner's sessions".to_string(),
                ));
            }
        }
        let before = state.sessions.len();
        state.sessions.retain(|s| {
            if s.user_id != target_user_id {
                return true;
            }
            actor.user_id == target_user_id
                && constant_time_eq(s.token_hash.as_bytes(), current_hash.as_bytes())
        });
        let revoked_count = before.saturating_sub(state.sessions.len());
        Self::push_audit(
            &mut state,
            Some(&actor),
            "auth.revoke_sessions",
            "user",
            Some(target_user_id),
            AuditOutcome::Allowed,
            Some(format!("revoked={revoked_count}")),
        );
        self.save_state(slug, state)?;
        Ok(RevokeUserSessionsResponse {
            user_id: target_user_id.to_string(),
            revoked_count,
        })
    }
}
