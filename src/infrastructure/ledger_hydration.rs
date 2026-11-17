// [LAYER: INFRASTRUCTURE]
//! Cold-start platform auth hydration (`accounts`, `tenants`, `api_tokens`) and atomic reservation/idempotency writes for `D1Ledger`.

use chrono::Utc;
use uuid::Uuid;

use crate::domain::types::{
    Capability, ExecutionRun, FabricError, InferenceTierKind, OutboxDispatchEntry,
    PlatformAccountRecord, PlatformApiTokenRecord, PlatformTenantRecord, ProviderKind, RunStatus,
};
use crate::infrastructure::CloudflareD1Client;
use crate::ledger::{D1Ledger, LedgerWalEntry};

impl D1Ledger {
    /// Strict idempotent run creation returning `409 Conflict` when an `idempotency_key`
    /// is reused with a different `model` or `requested_pool_id`.
    pub fn try_create_or_get_idempotent_run_with_pool(
        &self,
        tenant_id: &str,
        idempotency_key: Option<String>,
        model: String,
        provider: Option<ProviderKind>,
        required_capabilities: Vec<Capability>,
        requested_pool_id: Option<String>,
    ) -> Result<(ExecutionRun, bool), FabricError> {
        let mut guard = self.state.write();
        if let Some(ref key) = idempotency_key {
            if let Some(existing_run_id) = guard
                .idempotency_index
                .get(&(tenant_id.to_string(), key.clone()))
                .cloned()
            {
                if let Some(existing_run) = guard.runs.get(&existing_run_id).cloned() {
                    if existing_run.model != model
                        || (requested_pool_id.is_some()
                            && existing_run.requested_pool_id != requested_pool_id)
                    {
                        return Err(FabricError::Conflict(format!(
                            "idempotency_key '{key}' was already bound to model '{}' / pool {:?}",
                            existing_run.model, existing_run.requested_pool_id
                        )));
                    }
                    return Ok((existing_run, false));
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
        Ok((run, true))
    }

    /// Transactional commit of reservation AND outbox dispatch intent so a reserved run
    /// cannot disappear between DB write and queue publication.
    pub fn commit_reservation_and_outbox(
        &self,
        tenant_id: &str,
        run_id: &str,
        pool_id: &str,
        shard_id: &str,
        lease_id: &str,
        provider: ProviderKind,
    ) -> Result<(ExecutionRun, OutboxDispatchEntry), FabricError> {
        let mut guard = self.state.write();
        let run = guard
            .runs
            .get_mut(run_id)
            .ok_or_else(|| FabricError::RunNotFound(run_id.to_string()))?;
        if run.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: run.tenant_id.clone(),
            });
        }
        if !run.status.can_transition_to(RunStatus::Reserved) {
            return Err(FabricError::InvalidStateTransition {
                from: run.status,
                to: RunStatus::Reserved,
            });
        }

        run.pool_id = Some(pool_id.to_string());
        run.shard_id = Some(shard_id.to_string());
        run.lease_id = Some(lease_id.to_string());
        run.provider = Some(provider);
        run.status = RunStatus::Reserved;

        let updated_run = run.clone();
        let outbox_entry = OutboxDispatchEntry {
            entry_id: format!("outbox_{}", Uuid::new_v4().simple()),
            run_id: run_id.to_string(),
            tenant_id: tenant_id.to_string(),
            created_at: Utc::now(),
            dispatched: false,
        };
        guard.outbox.push(outbox_entry.clone());
        self.append_wal_locked(
            &LedgerWalEntry::CommitReservationAndOutbox {
                run: updated_run.clone(),
                outbox: outbox_entry.clone(),
            },
            &mut guard,
        );

        Ok((updated_run, outbox_entry))
    }
}

pub(crate) async fn hydrate_platform_auth_from_d1(
    ledger: &D1Ledger,
    d1: &CloudflareD1Client,
) -> Result<usize, FabricError> {
    let mut loaded = 0usize;
    if let Ok(rows) = d1
        .query(
            "SELECT a.account_id, a.email, a.display_name, COALESCE(a.password_hash, '') AS password_hash, a.status, a.created_at, a.updated_at, COALESCE((SELECT m.tenant_id FROM tenant_memberships m WHERE m.account_id = a.account_id AND m.status = 'active' LIMIT 1), '') AS primary_tenant_id FROM accounts a WHERE a.status = 'active'",
            vec![],
        )
        .await
    {
        let mut guard = ledger.state.write();
        for row in rows {
            if let (Some(aid), Some(email), Some(display_name)) = (
                row.get("account_id").and_then(|v| v.as_str()),
                row.get("email").and_then(|v| v.as_str()),
                row.get("display_name").and_then(|v| v.as_str()),
            ) {
                let primary_tid = row
                    .get("primary_tenant_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let acct = PlatformAccountRecord {
                    account_id: aid.to_string(),
                    email: email.to_string(),
                    display_name: display_name.to_string(),
                    password_hash: row
                        .get("password_hash")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    status: row
                        .get("status")
                        .and_then(|v| v.as_str())
                        .unwrap_or("active")
                        .to_string(),
                    primary_tenant_id: primary_tid,
                    created_at: row
                        .get("created_at")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    updated_at: row
                        .get("updated_at")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                };
                guard
                    .platform_accounts
                    .entry(acct.account_id.clone())
                    .or_insert(acct);
                loaded += 1;
            }
        }
    }

    if let Ok(rows) = d1
        .query(
            "SELECT t.tenant_id, t.name, t.slug, t.plan_tier, t.status, t.created_at, COALESCE((SELECT m.account_id FROM tenant_memberships m WHERE m.tenant_id = t.tenant_id AND m.role_id = 'tenant_owner' AND m.status = 'active' LIMIT 1), '') AS owner_account_id FROM tenants t WHERE t.status = 'active'",
            vec![],
        )
        .await
    {
        let mut guard = ledger.state.write();
        for row in rows {
            if let (Some(tid), Some(name), Some(slug)) = (
                row.get("tenant_id").and_then(|v| v.as_str()),
                row.get("name").and_then(|v| v.as_str()),
                row.get("slug").and_then(|v| v.as_str()),
            ) {
                let tier = row
                    .get("plan_tier")
                    .and_then(|v| v.as_str())
                    .and_then(InferenceTierKind::parse)
                    .unwrap_or_default();
                let ten = PlatformTenantRecord {
                    tenant_id: tid.to_string(),
                    name: name.to_string(),
                    slug: slug.to_string(),
                    plan_tier: tier,
                    status: row
                        .get("status")
                        .and_then(|v| v.as_str())
                        .unwrap_or("active")
                        .to_string(),
                    owner_account_id: row
                        .get("owner_account_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    created_at: row
                        .get("created_at")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                };
                guard
                    .platform_tenants
                    .entry(ten.tenant_id.clone())
                    .or_insert(ten);
                loaded += 1;
            }
        }
    }

    if let Ok(rows) = d1
        .query(
            "SELECT token_hash, token_id, tenant_id, account_id, role_id, label, scopes_override_json, expires_at, revoked_at, created_at FROM api_tokens WHERE revoked_at IS NULL",
            vec![],
        )
        .await
    {
        let mut guard = ledger.state.write();
        for row in rows {
            if let (Some(hash), Some(tid_tok), Some(tenant_id), Some(role_id)) = (
                row.get("token_hash").and_then(|v| v.as_str()),
                row.get("token_id").and_then(|v| v.as_str()),
                row.get("tenant_id").and_then(|v| v.as_str()),
                row.get("role_id").and_then(|v| v.as_str()),
            ) {
                let scopes_override = row
                    .get("scopes_override_json")
                    .and_then(|v| v.as_str())
                    .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok());
                let rec = PlatformApiTokenRecord {
                    token_hash: hash.to_string(),
                    token_id: tid_tok.to_string(),
                    tenant_id: tenant_id.to_string(),
                    account_id: row
                        .get("account_id")
                        .and_then(|v| v.as_str())
                        .map(ToString::to_string),
                    role_id: role_id.to_string(),
                    label: row
                        .get("label")
                        .and_then(|v| v.as_str())
                        .unwrap_or("default")
                        .to_string(),
                    scopes_override,
                    expires_at: row
                        .get("expires_at")
                        .and_then(|v| v.as_str())
                        .map(ToString::to_string),
                    revoked_at: row
                        .get("revoked_at")
                        .and_then(|v| v.as_str())
                        .map(ToString::to_string),
                    created_at: row
                        .get("created_at")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                };
                guard
                    .platform_api_tokens
                    .entry(rec.token_hash.clone())
                    .or_insert(rec);
                loaded += 1;
            }
        }
    }
    Ok(loaded)
}
