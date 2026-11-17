// [LAYER: INFRASTRUCTURE]
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::types::{
    AccountTierQuota, AttributionRecord, Capability, ExecutionRun, FabricError,
    OutboxDispatchEntry, ProviderKind, RunStatus, Shard, ShardQuotaState, WorkloadPool,
};
use crate::infrastructure::{wal_entry_to_d1_sql, CloudflareD1Client};
use crate::plumbing::{crypto::constant_time_eq, sync::SharedState};

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct LedgerState {
    pub(crate) tenant_tokens: HashMap<String, String>, // bearer_token -> tenant_id
    pub(crate) shards: HashMap<String, Shard>,
    pub(crate) pools: HashMap<String, WorkloadPool>,
    pub(crate) runs: HashMap<String, ExecutionRun>,
    #[serde(skip)]
    pub(crate) idempotency_index: HashMap<(String, String), String>, // (tenant_id, idempotency_key) -> run_id
    pub(crate) outbox: Vec<OutboxDispatchEntry>,
    pub(crate) attributions: Vec<AttributionRecord>,
    #[serde(default)]
    pub(crate) tier_assignments: HashMap<String, AccountTierQuota>,
    #[serde(
        default,
        with = "crate::infrastructure::ledger_snapshot::tuple_key_map"
    )]
    pub(crate) tenant_daily_usage: HashMap<(String, String), (u64, u64)>,
    #[serde(
        default,
        with = "crate::infrastructure::ledger_snapshot::tuple_key_map"
    )]
    pub(crate) shard_quotas: HashMap<(String, String), ShardQuotaState>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct PersistedCredential {
    pub(crate) revision: u32,
    pub(crate) nonce_hex: String,
    pub(crate) ciphertext_hex: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct PersistedLedgerSnapshot<'a> {
    pub(crate) tenant_tokens: &'a HashMap<String, String>,
    pub(crate) shards: &'a HashMap<String, Shard>,
    pub(crate) shard_credentials: HashMap<String, PersistedCredential>,
    pub(crate) pools: &'a HashMap<String, WorkloadPool>,
    pub(crate) runs: &'a HashMap<String, ExecutionRun>,
    pub(crate) outbox: &'a Vec<OutboxDispatchEntry>,
    pub(crate) attributions: &'a Vec<AttributionRecord>,
    pub(crate) tier_assignments: &'a HashMap<String, AccountTierQuota>,
    #[serde(with = "crate::infrastructure::ledger_snapshot::tuple_key_map")]
    pub(crate) tenant_daily_usage: &'a HashMap<(String, String), (u64, u64)>,
    #[serde(with = "crate::infrastructure::ledger_snapshot::tuple_key_map")]
    pub(crate) shard_quotas: &'a HashMap<(String, String), ShardQuotaState>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct LoadedLedgerSnapshot {
    pub(crate) tenant_tokens: HashMap<String, String>,
    #[serde(default)]
    pub(crate) shards: HashMap<String, Shard>,
    #[serde(default)]
    pub(crate) shard_credentials: HashMap<String, PersistedCredential>,
    pub(crate) pools: HashMap<String, WorkloadPool>,
    pub(crate) runs: HashMap<String, ExecutionRun>,
    pub(crate) outbox: Vec<OutboxDispatchEntry>,
    pub(crate) attributions: Vec<AttributionRecord>,
    #[serde(default)]
    pub(crate) tier_assignments: HashMap<String, AccountTierQuota>,
    #[serde(
        default,
        with = "crate::infrastructure::ledger_snapshot::tuple_key_map"
    )]
    pub(crate) tenant_daily_usage: HashMap<(String, String), (u64, u64)>,
    #[serde(
        default,
        with = "crate::infrastructure::ledger_snapshot::tuple_key_map"
    )]
    pub(crate) shard_quotas: HashMap<(String, String), ShardQuotaState>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum LedgerWalEntry {
    RegisterTenantToken {
        tenant_id: String,
        token: String,
    },
    UpsertShard {
        shard: Shard,
        cred: PersistedCredential,
    },
    UpsertPool {
        pool: WorkloadPool,
    },
    CreateRun {
        run: ExecutionRun,
    },
    TransitionRunStatus {
        run_id: String,
        status: RunStatus,
        error_message: Option<String>,
        completed_at: Option<DateTime<Utc>>,
    },
    CommitReservationAndOutbox {
        run: ExecutionRun,
        outbox: OutboxDispatchEntry,
    },
    MarkOutboxDispatched {
        entry_id: String,
        run_id: String,
        status: RunStatus,
    },
    ClaimExecution {
        run_id: String,
        attempt_id: String,
        status: RunStatus,
    },
    CommitTerminalSuccess {
        run: ExecutionRun,
        attribution: AttributionRecord,
    },
    EnsureDispatchedUnclaimed {
        run_id: String,
    },
    SetTenantTier {
        assignment: AccountTierQuota,
    },
    SetShardQuota {
        quota: ShardQuotaState,
    },
    RecordQuotaUsage {
        tenant_id: String,
        shard_id: String,
        window_date: String,
        runs_delta: u64,
        tokens_delta: u64,
    },
    InvalidateIdempotentRun {
        run_id: String,
    },
}

const WAL_COMPACTION_THRESHOLD: usize = 250;

/// D1 Run Ledger & Control Plane system of record with transactional outbox.
/// When opened with a `data_dir`, mutations are appended O(1) to `d1_wal.jsonl` and
/// periodically compacted into `d1_ledger.json`.
type CfD1WriteSender = Arc<
    std::sync::Mutex<
        Option<tokio::sync::mpsc::UnboundedSender<Vec<(String, Vec<serde_json::Value>)>>>,
    >,
>;

#[derive(Debug, Clone, Default)]
pub struct D1Ledger {
    pub(crate) state: SharedState<LedgerState>,
    pub(crate) snapshot_path: Option<PathBuf>,
    pub(crate) wal_path: Option<PathBuf>,
    pub(crate) wal_count: Arc<AtomicUsize>,
    pub(crate) cf_d1: Option<Arc<CloudflareD1Client>>,
    pub(crate) cf_write_tx: CfD1WriteSender,
}

impl D1Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_cloudflare(
        data_dir: Option<PathBuf>,
        cf_d1: Arc<CloudflareD1Client>,
    ) -> Result<Self, FabricError> {
        let mut ledger = match data_dir {
            Some(dir) => Self::open(dir)?,
            None => Self::new(),
        };
        ledger.cf_d1 = Some(cf_d1);
        Ok(ledger)
    }

    pub fn has_cloudflare(&self) -> bool {
        self.cf_d1.is_some()
    }

    pub(crate) fn apply_wal_entry(state: &mut LedgerState, entry: LedgerWalEntry) {
        match entry {
            LedgerWalEntry::RegisterTenantToken { tenant_id, token } => {
                state.tenant_tokens.insert(token, tenant_id);
            }
            LedgerWalEntry::UpsertShard { mut shard, cred } => {
                shard.credential.revision = cred.revision;
                shard.credential.nonce_hex = cred.nonce_hex;
                shard.credential.ciphertext_hex = cred.ciphertext_hex;
                state.shards.insert(shard.shard_id.clone(), shard);
            }
            LedgerWalEntry::UpsertPool { pool } => {
                state.pools.insert(pool.pool_id.clone(), pool);
            }
            LedgerWalEntry::CreateRun { run } => {
                state.runs.insert(run.run_id.clone(), run);
            }
            LedgerWalEntry::TransitionRunStatus {
                run_id,
                status,
                error_message,
                completed_at,
            } => {
                if let Some(run) = state.runs.get_mut(&run_id) {
                    run.status = status;
                    if error_message.is_some() {
                        run.error_message = error_message;
                    }
                    if completed_at.is_some() {
                        run.completed_at = completed_at;
                    }
                }
            }
            LedgerWalEntry::CommitReservationAndOutbox { run, outbox } => {
                state.runs.insert(run.run_id.clone(), run);
                state.outbox.push(outbox);
            }
            LedgerWalEntry::MarkOutboxDispatched {
                entry_id,
                run_id,
                status,
            } => {
                if let Some(item) = state.outbox.iter_mut().find(|o| o.entry_id == entry_id) {
                    item.dispatched = true;
                }
                if let Some(run) = state.runs.get_mut(&run_id) {
                    run.status = status;
                }
            }
            LedgerWalEntry::ClaimExecution {
                run_id,
                attempt_id,
                status,
            } => {
                if let Some(run) = state.runs.get_mut(&run_id) {
                    run.attempt_id = Some(attempt_id);
                    run.status = status;
                }
            }
            LedgerWalEntry::CommitTerminalSuccess { run, attribution } => {
                state.runs.insert(run.run_id.clone(), run);
                state.attributions.push(attribution);
            }
            LedgerWalEntry::EnsureDispatchedUnclaimed { run_id } => {
                let mut tenant_id = String::new();
                if let Some(run) = state.runs.get_mut(&run_id) {
                    run.status = RunStatus::Dispatched;
                    tenant_id = run.tenant_id.clone();
                }
                for item in state.outbox.iter_mut() {
                    if item.run_id == run_id && item.tenant_id == tenant_id {
                        item.dispatched = true;
                    }
                }
            }
            LedgerWalEntry::SetTenantTier { assignment } => {
                state
                    .tier_assignments
                    .insert(assignment.tenant_id.clone(), assignment);
            }
            LedgerWalEntry::SetShardQuota { quota } => {
                state
                    .shard_quotas
                    .insert((quota.tenant_id.clone(), quota.shard_id.clone()), quota);
            }
            LedgerWalEntry::RecordQuotaUsage {
                tenant_id,
                shard_id,
                window_date,
                runs_delta,
                tokens_delta,
            } => {
                let entry = state
                    .tenant_daily_usage
                    .entry((tenant_id.clone(), window_date.clone()))
                    .or_insert((0, 0));
                entry.0 = entry.0.saturating_add(runs_delta);
                entry.1 = entry.1.saturating_add(tokens_delta);

                if !shard_id.is_empty() {
                    let sq = state
                        .shard_quotas
                        .entry((tenant_id.clone(), shard_id.clone()))
                        .or_insert_with(|| ShardQuotaState {
                            tenant_id,
                            shard_id,
                            window_date: window_date.clone(),
                            daily_run_limit: None,
                            daily_token_limit: None,
                            runs_used: 0,
                            tokens_used: 0,
                        });
                    if sq.window_date != window_date {
                        sq.window_date = window_date;
                        sq.runs_used = 0;
                        sq.tokens_used = 0;
                    }
                    sq.runs_used = sq.runs_used.saturating_add(runs_delta);
                    sq.tokens_used = sq.tokens_used.saturating_add(tokens_delta);
                }
            }
            LedgerWalEntry::InvalidateIdempotentRun { run_id } => {
                if let Some(run) = state.runs.get_mut(&run_id) {
                    if let Some(key) = run.idempotency_key.take() {
                        state
                            .idempotency_index
                            .remove(&(run.tenant_id.clone(), key));
                    }
                }
            }
        }
    }

    pub(crate) fn append_wal_locked(&self, entry: &LedgerWalEntry, state: &LedgerState) {
        self.mirror_to_cloudflare(entry);
        let Some(ref wal_path) = self.wal_path else {
            return;
        };
        if let Ok(line) = serde_json::to_string(entry) {
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(wal_path) {
                let _ = writeln!(f, "{line}");
                let _ = f.flush();
            }
        }
        if self.wal_count.fetch_add(1, Ordering::Relaxed) + 1 >= WAL_COMPACTION_THRESHOLD {
            self.compact_locked(state);
        }
    }

    fn mirror_to_cloudflare(&self, entry: &LedgerWalEntry) {
        let Some(ref d1) = self.cf_d1 else {
            return;
        };
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let stmts = wal_entry_to_d1_sql(entry);
        if stmts.is_empty() {
            return;
        }
        let mut guard = match self.cf_write_tx.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if guard.is_none() {
            let (tx, mut rx) =
                tokio::sync::mpsc::unbounded_channel::<Vec<(String, Vec<serde_json::Value>)>>();
            let d1_client = Arc::clone(d1);
            handle.spawn(async move {
                while let Some(batch) = rx.recv().await {
                    for (sql, params) in batch {
                        let _ = d1_client.query(&sql, params).await;
                    }
                }
            });
            *guard = Some(tx);
        }
        if let Some(ref tx) = *guard {
            let _ = tx.send(stmts);
        }
    }

    pub fn register_tenant_token(&self, tenant_id: &str, token: &str) {
        let mut guard = self.state.write();
        if let Some(existing_tid) = guard.tenant_tokens.get(token) {
            if existing_tid != tenant_id {
                return;
            }
        }
        guard
            .tenant_tokens
            .insert(token.to_string(), tenant_id.to_string());
        self.append_wal_locked(
            &LedgerWalEntry::RegisterTenantToken {
                tenant_id: tenant_id.to_string(),
                token: token.to_string(),
            },
            &guard,
        );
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
        let cred = PersistedCredential {
            revision: shard.credential.revision,
            nonce_hex: shard.credential.nonce_hex.clone(),
            ciphertext_hex: shard.credential.ciphertext_hex.clone(),
        };
        guard.shards.insert(shard.shard_id.clone(), shard.clone());
        self.append_wal_locked(&LedgerWalEntry::UpsertShard { shard, cred }, &guard);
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
        guard.pools.insert(pool.pool_id.clone(), pool.clone());
        self.append_wal_locked(&LedgerWalEntry::UpsertPool { pool }, &guard);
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
        };

        if let Some(key) = idempotency_key {
            guard
                .idempotency_index
                .insert((tenant_id.to_string(), key), run_id.clone());
        }
        guard.runs.insert(run_id, run.clone());
        self.append_wal_locked(&LedgerWalEntry::CreateRun { run: run.clone() }, &guard);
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
        if target.is_terminal() && run.completed_at.is_none() {
            run.completed_at = Some(Utc::now());
        }
        let updated = run.clone();
        self.append_wal_locked(
            &LedgerWalEntry::TransitionRunStatus {
                run_id: updated.run_id.clone(),
                status: updated.status,
                error_message: updated.error_message.clone(),
                completed_at: updated.completed_at,
            },
            &guard,
        );
        Ok(updated)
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
            &guard,
        );

        Ok((updated_run, outbox_entry))
    }
}
