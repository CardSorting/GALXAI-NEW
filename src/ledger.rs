// [LAYER: INFRASTRUCTURE]
use chrono::Utc;
use std::collections::HashMap;
use uuid::Uuid;

use crate::domain::interfaces::ID1Ledger;
use crate::domain::types::{
    AttributionRecord, Capability, ExecutionRun, FabricError, OutboxDispatchEntry, ProviderKind,
    RunStatus, Shard, UsageRecord, WorkloadPool,
};
use crate::plumbing::{crypto::constant_time_eq, sync::SharedState};

#[derive(Debug, Default)]
struct LedgerState {
    tenant_tokens: HashMap<String, String>, // bearer_token -> tenant_id
    shards: HashMap<String, Shard>,
    pools: HashMap<String, WorkloadPool>,
    runs: HashMap<String, ExecutionRun>,
    idempotency_index: HashMap<(String, String), String>, // (tenant_id, idempotency_key) -> run_id
    outbox: Vec<OutboxDispatchEntry>,
    attributions: Vec<AttributionRecord>,
}

/// D1 Run Ledger & Control Plane system of record with transactional outbox
#[derive(Debug, Clone, Default)]
pub struct D1Ledger {
    state: SharedState<LedgerState>,
}

impl D1Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_tenant_token(&self, tenant_id: &str, token: &str) {
        let mut guard = self.state.write();
        guard
            .tenant_tokens
            .insert(token.to_string(), tenant_id.to_string());
    }

    pub fn authenticate_token(&self, token: &str) -> Result<String, FabricError> {
        let guard = self.state.read();
        guard
            .tenant_tokens
            .iter()
            .find(|(stored, _)| constant_time_eq(stored.as_bytes(), token.as_bytes()))
            .map(|(_, tenant_id)| tenant_id.clone())
            .ok_or(FabricError::Unauthorized)
    }

    pub fn upsert_shard(&self, shard: Shard) -> Result<(), FabricError> {
        let mut guard = self.state.write();
        if let Some(existing) = guard.shards.get(&shard.shard_id) {
            if existing.tenant_id != shard.tenant_id {
                return Err(FabricError::CrossTenantAccess {
                    expected: existing.tenant_id.clone(),
                    actual: shard.tenant_id,
                });
            }
        }
        guard.shards.insert(shard.shard_id.clone(), shard);
        Ok(())
    }

    pub fn get_shard_for_tenant(
        &self,
        tenant_id: &str,
        shard_id: &str,
    ) -> Result<Shard, FabricError> {
        let guard = self.state.read();
        let shard = guard
            .shards
            .get(shard_id)
            .ok_or_else(|| FabricError::ShardNotFound(shard_id.to_string()))?;
        if shard.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: shard.tenant_id.clone(),
            });
        }
        Ok(shard.clone())
    }

    pub fn list_shards_for_tenant(&self, tenant_id: &str) -> Vec<Shard> {
        let guard = self.state.read();
        guard
            .shards
            .values()
            .filter(|s| s.tenant_id == tenant_id)
            .cloned()
            .collect()
    }

    pub fn upsert_pool(&self, pool: WorkloadPool) -> Result<(), FabricError> {
        let mut guard = self.state.write();
        if let Some(existing) = guard.pools.get(&pool.pool_id) {
            if existing.tenant_id != pool.tenant_id {
                return Err(FabricError::CrossTenantAccess {
                    expected: existing.tenant_id.clone(),
                    actual: pool.tenant_id,
                });
            }
        }
        // Verify every referenced shard belongs to the same tenant (never share customer credentials across tenants!)
        for shard_id in &pool.shard_ids {
            let shard = guard
                .shards
                .get(shard_id)
                .ok_or_else(|| FabricError::ShardNotFound(shard_id.clone()))?;
            if shard.tenant_id != pool.tenant_id {
                return Err(FabricError::CrossTenantAccess {
                    expected: pool.tenant_id.clone(),
                    actual: shard.tenant_id.clone(),
                });
            }
        }
        guard.pools.insert(pool.pool_id.clone(), pool);
        Ok(())
    }

    pub fn get_pool_for_tenant(
        &self,
        tenant_id: &str,
        pool_id: &str,
    ) -> Result<WorkloadPool, FabricError> {
        let guard = self.state.read();
        let pool = guard
            .pools
            .get(pool_id)
            .ok_or_else(|| FabricError::PoolNotFound(pool_id.to_string()))?;
        if pool.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: pool.tenant_id.clone(),
            });
        }
        Ok(pool.clone())
    }

    pub fn list_pools_for_tenant(&self, tenant_id: &str) -> Vec<WorkloadPool> {
        let guard = self.state.read();
        guard
            .pools
            .values()
            .filter(|p| p.tenant_id == tenant_id)
            .cloned()
            .collect()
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

        let run_id = format!("run_{}", Uuid::new_v4().simple());
        let run = ExecutionRun {
            run_id: run_id.clone(),
            tenant_id: tenant_id.to_string(),
            idempotency_key: idempotency_key.clone(),
            pool_id: None,
            shard_id: None,
            lease_id: None,
            provider,
            model,
            required_capabilities,
            status: RunStatus::Created,
            attempt_id: None,
            result_manifest_key: None,
            usage: None,
            error_message: None,
            created_at: Utc::now(),
            completed_at: None,
        };

        if let Some(key) = idempotency_key {
            guard
                .idempotency_index
                .insert((tenant_id.to_string(), key), run_id.clone());
        }
        guard.runs.insert(run_id, run.clone());
        (run, true)
    }

    pub fn transition_run_status(
        &self,
        tenant_id: &str,
        run_id: &str,
        target: RunStatus,
        error_message: Option<String>,
    ) -> Result<ExecutionRun, FabricError> {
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
        if !run.status.can_transition_to(target) {
            return Err(FabricError::InvalidStateTransition {
                from: run.status,
                to: target,
            });
        }
        run.status = target;
        if let Some(msg) = error_message {
            run.error_message = Some(msg);
        }
        if target.is_terminal() {
            run.completed_at = Some(Utc::now());
        }
        Ok(run.clone())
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

        Ok((updated_run, outbox_entry))
    }

    pub fn mark_outbox_dispatched(
        &self,
        tenant_id: &str,
        run_id: &str,
        entry_id: &str,
    ) -> Result<ExecutionRun, FabricError> {
        let mut guard = self.state.write();
        let entry_opt = guard
            .outbox
            .iter_mut()
            .find(|item| item.entry_id == entry_id);
        match entry_opt {
            Some(item) if !item.dispatched => {
                item.dispatched = true;
            }
            _ => {
                return Err(FabricError::DuplicateExecutionClaim {
                    run_id: run_id.to_string(),
                });
            }
        }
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
        if run.status == RunStatus::Reserved {
            run.status = RunStatus::Dispatched;
        }
        let updated_run = run.clone();
        Ok(updated_run)
    }

    pub fn pending_outbox_entries(&self) -> Vec<OutboxDispatchEntry> {
        let guard = self.state.read();
        guard
            .outbox
            .iter()
            .filter(|e| !e.dispatched)
            .cloned()
            .collect()
    }

    /// Atomic execution claim protecting against at-least-once duplicate queue delivery.
    pub fn claim_execution(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<(ExecutionRun, String), FabricError> {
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
        if run.attempt_id.is_some() || run.status != RunStatus::Dispatched {
            return Err(FabricError::DuplicateExecutionClaim {
                run_id: run_id.to_string(),
            });
        }
        let attempt_id = format!("att_{}", Uuid::new_v4().simple());
        run.attempt_id = Some(attempt_id.clone());
        run.status = RunStatus::Streaming;
        Ok((run.clone(), attempt_id))
    }

    /// Settle terminal success outcome and record usage attribution atomically.
    pub fn commit_terminal_success(
        &self,
        tenant_id: &str,
        run_id: &str,
        manifest_key: String,
        usage: UsageRecord,
    ) -> Result<ExecutionRun, FabricError> {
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
        if run.status == RunStatus::Streaming || run.status == RunStatus::Dispatched {
            run.status = RunStatus::Finalizing;
        }
        if !run.status.can_transition_to(RunStatus::Succeeded)
            && run.status != RunStatus::Reconciling
        {
            return Err(FabricError::InvalidStateTransition {
                from: run.status,
                to: RunStatus::Succeeded,
            });
        }
        run.status = RunStatus::Succeeded;
        run.result_manifest_key = Some(manifest_key);
        run.usage = Some(usage.clone());
        run.completed_at = Some(Utc::now());

        let pool_id = run.pool_id.clone().unwrap_or_default();
        let shard_id = run.shard_id.clone().unwrap_or_default();
        let provider = run.provider.unwrap_or(ProviderKind::OpenAI);
        let model = run.model.clone();
        let updated_run = run.clone();

        guard.attributions.push(AttributionRecord {
            attribution_id: format!("attr_{}", Uuid::new_v4().simple()),
            tenant_id: tenant_id.to_string(),
            run_id: run_id.to_string(),
            pool_id,
            shard_id,
            provider,
            model,
            usage,
            recorded_at: Utc::now(),
        });

        Ok(updated_run)
    }

    pub fn get_run_for_tenant(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ExecutionRun, FabricError> {
        let guard = self.state.read();
        let run = guard
            .runs
            .get(run_id)
            .ok_or_else(|| FabricError::RunNotFound(run_id.to_string()))?;
        if run.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: run.tenant_id.clone(),
            });
        }
        Ok(run.clone())
    }

    pub fn list_runs_for_tenant(&self, tenant_id: &str) -> Vec<ExecutionRun> {
        let guard = self.state.read();
        let mut runs: Vec<ExecutionRun> = guard
            .runs
            .values()
            .filter(|r| r.tenant_id == tenant_id)
            .cloned()
            .collect();
        runs.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.run_id.cmp(&b.run_id))
        });
        runs
    }

    pub fn list_non_terminal_runs(&self) -> Vec<ExecutionRun> {
        let guard = self.state.read();
        guard
            .runs
            .values()
            .filter(|r| !r.status.is_terminal())
            .cloned()
            .collect()
    }

    /// Re-queues an interrupted run that had not yet been claimed by a runner (`attempt_id.is_none()`),
    /// ensuring `status` is `Dispatched`.
    pub fn ensure_dispatched_unclaimed(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<Option<ExecutionRun>, FabricError> {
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
        if run.attempt_id.is_none()
            && (run.status == RunStatus::Reserved || run.status == RunStatus::Dispatched)
        {
            run.status = RunStatus::Dispatched;
            let updated_run = run.clone();
            for entry in guard.outbox.iter_mut() {
                if entry.run_id == run_id && entry.tenant_id == tenant_id {
                    entry.dispatched = true;
                }
            }
            return Ok(Some(updated_run));
        }
        Ok(None)
    }

    pub fn list_attributions_for_tenant(&self, tenant_id: &str) -> Vec<AttributionRecord> {
        let guard = self.state.read();
        guard
            .attributions
            .iter()
            .filter(|a| a.tenant_id == tenant_id)
            .cloned()
            .collect()
    }
}

impl ID1Ledger for D1Ledger {
    fn register_tenant_token(&self, tenant_id: &str, token: &str) {
        D1Ledger::register_tenant_token(self, tenant_id, token);
    }

    fn authenticate_token(&self, token: &str) -> Result<String, FabricError> {
        D1Ledger::authenticate_token(self, token)
    }

    fn upsert_shard(&self, shard: Shard) -> Result<(), FabricError> {
        D1Ledger::upsert_shard(self, shard)
    }

    fn get_shard_for_tenant(&self, tenant_id: &str, shard_id: &str) -> Result<Shard, FabricError> {
        D1Ledger::get_shard_for_tenant(self, tenant_id, shard_id)
    }

    fn list_shards_for_tenant(&self, tenant_id: &str) -> Vec<Shard> {
        D1Ledger::list_shards_for_tenant(self, tenant_id)
    }

    fn upsert_pool(&self, pool: WorkloadPool) -> Result<(), FabricError> {
        D1Ledger::upsert_pool(self, pool)
    }

    fn get_pool_for_tenant(
        &self,
        tenant_id: &str,
        pool_id: &str,
    ) -> Result<WorkloadPool, FabricError> {
        D1Ledger::get_pool_for_tenant(self, tenant_id, pool_id)
    }

    fn list_pools_for_tenant(&self, tenant_id: &str) -> Vec<WorkloadPool> {
        D1Ledger::list_pools_for_tenant(self, tenant_id)
    }

    fn get_run_for_tenant(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ExecutionRun, FabricError> {
        D1Ledger::get_run_for_tenant(self, tenant_id, run_id)
    }

    fn list_runs_for_tenant(&self, tenant_id: &str) -> Vec<ExecutionRun> {
        D1Ledger::list_runs_for_tenant(self, tenant_id)
    }
}
