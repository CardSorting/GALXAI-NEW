// [LAYER: INFRASTRUCTURE]
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::types::{
    AccountTierQuota, AttributionRecord, Capability, ExecutionRun, FabricError,
    OutboxDispatchEntry, PlatformAccountRecord, PlatformApiTokenRecord, PlatformAuditRecord,
    PlatformTenantRecord, ProviderKind, RunStatus, Shard, ShardAvailability, ShardQuotaState,
    WorkloadPool,
};
use crate::infrastructure::{wal_entry_to_d1_sql, CloudflareD1Client};
use crate::plumbing::{crypto::sha256_hex, sync::SharedState};

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct LedgerState {
    pub(crate) tenant_tokens: HashMap<String, String>, // bearer_token_hash ("sha256:...") or legacy raw -> tenant_id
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
    #[serde(default)]
    pub(crate) platform_accounts: HashMap<String, PlatformAccountRecord>,
    #[serde(default)]
    pub(crate) platform_tenants: HashMap<String, PlatformTenantRecord>,
    #[serde(default)]
    pub(crate) platform_api_tokens: HashMap<String, PlatformApiTokenRecord>,
    #[serde(default)]
    pub(crate) platform_audit_log: Vec<PlatformAuditRecord>,
    #[serde(skip)]
    pub(crate) auth_login_failures: HashMap<String, (u32, Option<DateTime<Utc>>)>,
    #[serde(skip)]
    pub(crate) inflight_quota_runs: HashMap<(String, String), std::collections::HashSet<String>>,
    #[serde(skip)]
    pub(crate) last_applied_seq: u64,
    #[serde(skip)]
    pub(crate) compacted_seq: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    pub(crate) platform_accounts: &'a HashMap<String, PlatformAccountRecord>,
    pub(crate) platform_tenants: &'a HashMap<String, PlatformTenantRecord>,
    pub(crate) platform_api_tokens: &'a HashMap<String, PlatformApiTokenRecord>,
    pub(crate) platform_audit_log: &'a Vec<PlatformAuditRecord>,
    #[serde(default)]
    pub(crate) compacted_seq: u64,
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
    #[serde(default)]
    pub(crate) platform_accounts: HashMap<String, PlatformAccountRecord>,
    #[serde(default)]
    pub(crate) platform_tenants: HashMap<String, PlatformTenantRecord>,
    #[serde(default)]
    pub(crate) platform_api_tokens: HashMap<String, PlatformApiTokenRecord>,
    #[serde(default)]
    pub(crate) platform_audit_log: Vec<PlatformAuditRecord>,
    #[serde(default)]
    pub(crate) compacted_seq: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    UpsertPlatformSignup {
        account: PlatformAccountRecord,
        tenant: PlatformTenantRecord,
        token: PlatformApiTokenRecord,
        assignment: AccountTierQuota,
    },
    UpsertPlatformToken {
        token: PlatformApiTokenRecord,
    },
    RevokePlatformToken {
        token_hash: String,
        revoked_at: String,
    },
    AppendPlatformAudit {
        record: PlatformAuditRecord,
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

#[derive(Clone, Default)]
pub struct D1Ledger {
    pub(crate) state: SharedState<LedgerState>,
    pub(crate) snapshot_path: Option<PathBuf>,
    pub(crate) wal_path: Option<PathBuf>,
    pub(crate) wal_count: Arc<AtomicUsize>,
    pub(crate) cf_d1: Option<Arc<CloudflareD1Client>>,
    pub(crate) cf_write_tx: CfD1WriteSender,
}

impl std::fmt::Debug for D1Ledger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("D1Ledger")
            .field("snapshot_path", &self.snapshot_path)
            .field("wal_path", &self.wal_path)
            .field("wal_count", &self.wal_count)
            .field("has_cf_d1", &self.cf_d1.is_some())
            .field("tenant_tokens", &"[REDACTED]")
            .finish()
    }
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
            other @ (LedgerWalEntry::UpsertPlatformSignup { .. }
            | LedgerWalEntry::UpsertPlatformToken { .. }
            | LedgerWalEntry::RevokePlatformToken { .. }
            | LedgerWalEntry::AppendPlatformAudit { .. }) => {
                crate::infrastructure::ledger_auth::apply_auth_wal_entry(state, other);
            }
        }
    }

    pub(crate) fn append_wal_locked(&self, entry: &LedgerWalEntry, state: &mut LedgerState) {
        self.mirror_to_cloudflare(entry);
        self.write_wal_record_locked(entry, state, WAL_COMPACTION_THRESHOLD);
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
        let token_key = format!("sha256:{}", sha256_hex(token.as_bytes()));
        let mut guard = self.state.write();
        if let Some(existing_tid) = guard
            .tenant_tokens
            .get(&token_key)
            .or_else(|| guard.tenant_tokens.get(token))
        {
            if existing_tid != tenant_id {
                return;
            }
        }
        guard
            .tenant_tokens
            .insert(token_key.clone(), tenant_id.to_string());
        self.append_wal_locked(
            &LedgerWalEntry::RegisterTenantToken {
                tenant_id: tenant_id.to_string(),
                token: token_key,
            },
            &mut guard,
        );
    }

    pub fn authenticate_token(&self, token: &str) -> Result<String, FabricError> {
        self.authenticate_principal(token).map(|p| p.tenant_id)
    }

    pub fn upsert_shard(&self, mut shard: Shard) -> Result<(), FabricError> {
        let mut guard = self.state.write();
        if let Some(existing) = guard.shards.get(&shard.shard_id) {
            if existing.tenant_id != shard.tenant_id {
                return Err(FabricError::CrossTenantAccess {
                    expected: existing.tenant_id.clone(),
                    actual: shard.tenant_id,
                });
            }
            // Preserve live concurrency leases, active cooldowns, and recent failures atomically under lock.
            shard.active_leases = existing.active_leases.clone();
            let now = Utc::now();
            shard.cooldown_until = existing.cooldown_until.filter(|until| *until > now);
            shard.availability = if shard.cooldown_until.is_some() {
                ShardAvailability::Cooldown
            } else {
                ShardAvailability::Eligible
            };
            shard.failure_history = existing.failure_history.clone();
        }
        let cred = PersistedCredential {
            revision: shard.credential.revision,
            nonce_hex: shard.credential.nonce_hex.clone(),
            ciphertext_hex: shard.credential.ciphertext_hex.clone(),
        };
        guard.shards.insert(shard.shard_id.clone(), shard.clone());
        self.append_wal_locked(&LedgerWalEntry::UpsertShard { shard, cred }, &mut guard);
        Ok(())
    }

    /// Atomically mutates an existing shard under `D1Ledger`'s write lock without clobbering
    /// concurrent lease or cooldown state.
    pub fn mutate_shard_for_tenant<F>(
        &self,
        tenant_id: &str,
        shard_id: &str,
        mutator: F,
    ) -> Result<Shard, FabricError>
    where
        F: FnOnce(&mut Shard) -> Result<(), FabricError>,
    {
        let mut guard = self.state.write();
        let updated = {
            let shard = guard
                .shards
                .get_mut(shard_id)
                .ok_or_else(|| FabricError::ShardNotFound(shard_id.to_string()))?;
            if shard.tenant_id != tenant_id {
                return Err(FabricError::CrossTenantAccess {
                    expected: tenant_id.to_string(),
                    actual: shard.tenant_id.clone(),
                });
            }
            mutator(shard)?;
            shard.clone()
        };
        let cred = PersistedCredential {
            revision: updated.credential.revision,
            nonce_hex: updated.credential.nonce_hex.clone(),
            ciphertext_hex: updated.credential.ciphertext_hex.clone(),
        };
        self.append_wal_locked(
            &LedgerWalEntry::UpsertShard {
                shard: updated.clone(),
                cred,
            },
            &mut guard,
        );
        Ok(updated)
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
        self.append_wal_locked(&LedgerWalEntry::UpsertPool { pool }, &mut guard);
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
        self.create_or_get_idempotent_run_with_pool(
            tenant_id,
            idempotency_key,
            model,
            provider,
            required_capabilities,
            None,
        )
    }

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
        if target.is_terminal() {
            for ((tid, _), set) in guard.inflight_quota_runs.iter_mut() {
                if tid == tenant_id {
                    set.remove(run_id);
                }
            }
        }
        self.append_wal_locked(
            &LedgerWalEntry::TransitionRunStatus {
                run_id: updated.run_id.clone(),
                status: updated.status,
                error_message: updated.error_message.clone(),
                completed_at: updated.completed_at,
            },
            &mut guard,
        );
        Ok(updated)
    }
}
