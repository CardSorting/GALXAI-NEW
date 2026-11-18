// [LAYER: INFRASTRUCTURE]
//! Tenant lifecycle status governance and app/installation-scoped idempotency for `D1Ledger`.

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    Capability, ExecutionRun, FabricError, InferenceTierKind, PlatformTenantRecord, ProviderKind,
    RunStatus, TenantLifecycleStatus,
};
use crate::ledger::{D1Ledger, LedgerState, LedgerWalEntry};

const MAX_AUDIT_RECORDS_PER_TENANT: usize = 500;

pub(crate) fn apply_auth_wal_entry(state: &mut LedgerState, entry: LedgerWalEntry) {
    match entry {
        LedgerWalEntry::UpsertPlatformSignup {
            account,
            tenant,
            token,
            assignment,
        } => {
            state
                .platform_accounts
                .insert(account.account_id.clone(), account);
            state
                .platform_tenants
                .insert(tenant.tenant_id.clone(), tenant);
            state
                .platform_api_tokens
                .insert(token.token_hash.clone(), token);
            state
                .tier_assignments
                .insert(assignment.tenant_id.clone(), assignment);
        }
        LedgerWalEntry::UpsertPlatformToken { token } => {
            state
                .platform_api_tokens
                .insert(token.token_hash.clone(), token);
        }
        LedgerWalEntry::RevokePlatformToken {
            token_hash,
            revoked_at,
        } => {
            if let Some(rec) = state.platform_api_tokens.get_mut(&token_hash) {
                rec.revoked_at = Some(revoked_at);
            }
            state.tenant_tokens.remove(&format!("sha256:{token_hash}"));
        }
        LedgerWalEntry::AppendPlatformAudit { record } => {
            let tid = record.tenant_id.clone();
            state.platform_audit_log.push(record);
            let tenant_count = state
                .platform_audit_log
                .iter()
                .filter(|r| r.tenant_id == tid)
                .count();
            if tenant_count > MAX_AUDIT_RECORDS_PER_TENANT {
                let mut to_remove = tenant_count - MAX_AUDIT_RECORDS_PER_TENANT;
                state.platform_audit_log.retain(|r| {
                    if r.tenant_id == tid && to_remove > 0 {
                        to_remove -= 1;
                        false
                    } else {
                        true
                    }
                });
            }
        }
        _ => {}
    }
}

impl D1Ledger {
    pub(crate) fn build_new_execution_run(
        tenant_id: &str,
        idempotency_key: Option<String>,
        model: String,
        provider: Option<ProviderKind>,
        required_capabilities: Vec<Capability>,
        requested_pool_id: Option<String>,
    ) -> ExecutionRun {
        ExecutionRun {
            run_id: format!("run_{}", Uuid::new_v4().simple()),
            tenant_id: tenant_id.to_string(),
            application_id: None,
            tenant_application_id: None,
            installation_epoch: None,
            idempotency_key,
            pool_id: None,
            requested_pool_id,
            shard_id: None,
            lease_id: None,
            provider,
            requested_provider: provider,
            model,
            required_capabilities,
            status: RunStatus::Created,
            attempt_id: None,
            result_manifest_key: None,
            usage: None,
            error_message: None,
            created_at: Utc::now(),
            completed_at: None,
        }
    }

    /// Creates a new ExecutionRun or returns the existing one if `(tenant_id, idempotency_key)` was already submitted.
    /// Returns `(ExecutionRun, is_newly_created)`.
    pub fn create_or_get_idempotent_run(
        &self,
        tenant_id: &str,
        idempotency_key: Option<String>,
        model: String,
        provider: Option<ProviderKind>,
        required_capabilities: Vec<Capability>,
    ) -> (ExecutionRun, bool) {
        self.create_or_get_idempotent_run_with_pool(
            tenant_id,
            idempotency_key,
            model,
            provider,
            required_capabilities,
            None,
        )
    }

    pub fn create_or_get_idempotent_run_with_pool(
        &self,
        tenant_id: &str,
        idempotency_key: Option<String>,
        model: String,
        provider: Option<ProviderKind>,
        required_capabilities: Vec<Capability>,
        requested_pool_id: Option<String>,
    ) -> (ExecutionRun, bool) {
        let mut guard = self.state.write();
        if let Some(ref key) = idempotency_key {
            if let Some(existing_run_id) = guard
                .idempotency_index
                .get(&(tenant_id.to_string(), key.clone()))
                .cloned()
            {
                if let Some(existing_run) = guard.runs.get(&existing_run_id).cloned() {
                    return (existing_run, false);
                }
            }
        }
        let run = Self::build_new_execution_run(
            tenant_id,
            idempotency_key.clone(),
            model,
            provider,
            required_capabilities,
            requested_pool_id,
        );
        if let Some(key) = idempotency_key {
            guard
                .idempotency_index
                .insert((tenant_id.to_string(), key), run.run_id.clone());
        }
        guard.runs.insert(run.run_id.clone(), run.clone());
        self.append_wal_locked(&LedgerWalEntry::CreateRun { run: run.clone() }, &mut guard);
        (run, true)
    }

    /// Computes an idempotency map key isolated by tenant, application, and installation.
    pub(crate) fn scoped_idempotency_key(
        app_id: Option<&str>,
        inst_id: Option<&str>,
        raw_key: &str,
    ) -> String {
        match (
            app_id.map(str::trim).filter(|s| !s.is_empty()),
            inst_id.map(str::trim).filter(|s| !s.is_empty()),
        ) {
            (None, None) => raw_key.to_string(),
            (a, i) => format!("{}|{}|{raw_key}", a.unwrap_or(""), i.unwrap_or("")),
        }
    }

    pub fn set_tenant_status(
        &self,
        tenant_id: &str,
        status: TenantLifecycleStatus,
    ) -> Result<TenantLifecycleStatus, FabricError> {
        let now = Utc::now().to_rfc3339();
        let status_str = status.as_str().to_string();
        let mut guard = self.state.write();
        if !guard.platform_tenants.contains_key(tenant_id) {
            let tier = guard
                .tier_assignments
                .get(tenant_id)
                .map(|a| a.tier)
                .unwrap_or(InferenceTierKind::Standard);
            guard.platform_tenants.insert(
                tenant_id.to_string(),
                PlatformTenantRecord {
                    tenant_id: tenant_id.to_string(),
                    name: tenant_id.to_string(),
                    slug: tenant_id.to_string(),
                    plan_tier: tier,
                    status: status_str.clone(),
                    owner_account_id: String::new(),
                    created_at: now,
                },
            );
        }
        let entry = LedgerWalEntry::UpdateTenantStatus {
            tenant_id: tenant_id.to_string(),
            status: status_str,
        };
        Self::apply_wal_entry(&mut guard, entry.clone());
        self.append_wal_locked(&entry, &mut guard);
        Ok(status)
    }

    pub fn get_tenant_status(&self, tenant_id: &str) -> TenantLifecycleStatus {
        let guard = self.state.read();
        guard
            .platform_tenants
            .get(tenant_id)
            .and_then(|t| TenantLifecycleStatus::parse(&t.status))
            .unwrap_or(TenantLifecycleStatus::Active)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn try_create_or_get_idempotent_run_scoped(
        &self,
        tenant_id: &str,
        idempotency_key: Option<String>,
        model: String,
        provider: Option<ProviderKind>,
        required_capabilities: Vec<Capability>,
        requested_pool_id: Option<String>,
        application_id: Option<String>,
        tenant_application_id: Option<String>,
        installation_epoch: Option<u64>,
    ) -> Result<(ExecutionRun, bool), FabricError> {
        let mut guard = self.state.write();
        let scoped_key = idempotency_key.as_deref().map(|k| {
            Self::scoped_idempotency_key(
                application_id.as_deref(),
                tenant_application_id.as_deref(),
                k,
            )
        });
        if let (Some(ref raw_key), Some(ref skey)) = (&idempotency_key, &scoped_key) {
            if let Some(existing_run_id) = guard
                .idempotency_index
                .get(&(tenant_id.to_string(), skey.clone()))
                .cloned()
            {
                if let Some(existing_run) = guard.runs.get(&existing_run_id).cloned() {
                    if existing_run.model != model
                        || (requested_pool_id.is_some()
                            && existing_run.requested_pool_id != requested_pool_id)
                    {
                        return Err(FabricError::Conflict(format!(
                            "idempotency_key '{raw_key}' was already bound to model '{}' / pool {:?}",
                            existing_run.model, existing_run.requested_pool_id
                        )));
                    }
                    return Ok((existing_run, false));
                }
            }
        }
        let mut run = Self::build_new_execution_run(
            tenant_id,
            idempotency_key,
            model,
            provider,
            required_capabilities,
            requested_pool_id,
        );
        run.application_id = application_id;
        run.tenant_application_id = tenant_application_id;
        run.installation_epoch = installation_epoch;
        if let Some(skey) = scoped_key {
            guard
                .idempotency_index
                .insert((tenant_id.to_string(), skey), run.run_id.clone());
        }
        guard.runs.insert(run.run_id.clone(), run.clone());
        self.append_wal_locked(&LedgerWalEntry::CreateRun { run: run.clone() }, &mut guard);
        Ok((run, true))
    }

    pub fn cancel_pending_runs_for_boundary(
        &self,
        tenant_id: &str,
        application_id: Option<&str>,
        tenant_application_id: Option<&str>,
        reason: &str,
    ) -> usize {
        let mut guard = self.state.write();
        let now = Utc::now();
        let matching_ids: Vec<String> = guard
            .runs
            .values()
            .filter(|r| {
                r.tenant_id == tenant_id
                    && !r.status.is_terminal()
                    && !matches!(r.status, RunStatus::Streaming | RunStatus::Finalizing)
                    && application_id.is_none_or(|a| r.application_id.as_deref() == Some(a))
                    && tenant_application_id
                        .is_none_or(|i| r.tenant_application_id.as_deref() == Some(i))
            })
            .map(|r| r.run_id.clone())
            .collect();

        let mut cancelled = 0usize;
        for rid in matching_ids {
            let entry_opt = if let Some(run) = guard.runs.get_mut(&rid) {
                let target = if run.status.can_transition_to(RunStatus::Rejected) {
                    RunStatus::Rejected
                } else if run.status.can_transition_to(RunStatus::Failed) {
                    RunStatus::Failed
                } else {
                    continue;
                };
                run.status = target;
                run.error_message = Some(reason.to_string());
                run.completed_at = Some(now);
                if let Some(ref key) = run.idempotency_key.take() {
                    let skey = Self::scoped_idempotency_key(
                        run.application_id.as_deref(),
                        run.tenant_application_id.as_deref(),
                        key,
                    );
                    guard
                        .idempotency_index
                        .remove(&(tenant_id.to_string(), skey));
                }
                cancelled += 1;
                Some(LedgerWalEntry::TransitionRunStatus {
                    run_id: rid.clone(),
                    tenant_id: tenant_id.to_string(),
                    status: target,
                    error_message: Some(reason.to_string()),
                    completed_at: Some(now),
                })
            } else {
                None
            };
            if let Some(entry) = entry_opt {
                self.append_wal_locked(&entry, &mut guard);
            }
            for ((tid, _), set) in guard.inflight_quota_runs.iter_mut() {
                if tid == tenant_id {
                    set.remove(&rid);
                }
            }
        }
        cancelled
    }
}
