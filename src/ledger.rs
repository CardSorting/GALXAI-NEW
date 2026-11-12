// [LAYER: INFRASTRUCTURE]
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use uuid::Uuid;

use crate::crypto::sha256_hex;
use crate::domain::interfaces::ID1Ledger;
use crate::domain::types::{
    AttributionRecord, Capability, EncryptedCredential, ExecutionRun, FabricError, ModelEvidence,
    OutboxDispatchEntry, ProviderKind, RunStatus, SelectionPolicy, Shard, ShardAvailability,
    UsageRecord, WorkloadPool,
};
use crate::infrastructure::CloudflareD1Client;
use crate::plumbing::{crypto::constant_time_eq, sync::SharedState};

#[derive(Debug, Default, Serialize, Deserialize)]
struct LedgerState {
    tenant_tokens: HashMap<String, String>, // bearer_token -> tenant_id
    shards: HashMap<String, Shard>,
    pools: HashMap<String, WorkloadPool>,
    runs: HashMap<String, ExecutionRun>,
    #[serde(skip)]
    idempotency_index: HashMap<(String, String), String>, // (tenant_id, idempotency_key) -> run_id
    outbox: Vec<OutboxDispatchEntry>,
    attributions: Vec<AttributionRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PersistedCredential {
    revision: u32,
    nonce_hex: String,
    ciphertext_hex: String,
}

#[derive(Debug, Serialize)]
struct PersistedLedgerSnapshot<'a> {
    tenant_tokens: &'a HashMap<String, String>,
    shards: &'a HashMap<String, Shard>,
    shard_credentials: HashMap<String, PersistedCredential>,
    pools: &'a HashMap<String, WorkloadPool>,
    runs: &'a HashMap<String, ExecutionRun>,
    outbox: &'a Vec<OutboxDispatchEntry>,
    attributions: &'a Vec<AttributionRecord>,
}

#[derive(Debug, Deserialize)]
struct LoadedLedgerSnapshot {
    tenant_tokens: HashMap<String, String>,
    shards: HashMap<String, Shard>,
    #[serde(default)]
    shard_credentials: HashMap<String, PersistedCredential>,
    pools: HashMap<String, WorkloadPool>,
    runs: HashMap<String, ExecutionRun>,
    outbox: Vec<OutboxDispatchEntry>,
    attributions: Vec<AttributionRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
enum LedgerWalEntry {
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
}

const WAL_COMPACTION_THRESHOLD: usize = 250;

/// D1 Run Ledger & Control Plane system of record with transactional outbox.
/// When opened with a `data_dir`, mutations are appended O(1) to `d1_wal.jsonl` and
/// periodically compacted into `d1_ledger.json`.
#[derive(Debug, Clone, Default)]
pub struct D1Ledger {
    state: SharedState<LedgerState>,
    snapshot_path: Option<PathBuf>,
    wal_path: Option<PathBuf>,
    wal_count: Arc<AtomicUsize>,
    cf_d1: Option<Arc<CloudflareD1Client>>,
    cf_write_tx: Arc<
        std::sync::Mutex<
            Option<tokio::sync::mpsc::UnboundedSender<Vec<(String, Vec<serde_json::Value>)>>>,
        >,
    >,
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

    fn load_state_from_disk(
        snapshot_path: &PathBuf,
        wal_path: &PathBuf,
    ) -> Result<(LedgerState, usize), FabricError> {
        let mut loaded = if snapshot_path.exists() {
            let raw = fs::read(snapshot_path)
                .map_err(|e| FabricError::BadRequest(format!("failed to read D1 snapshot: {e}")))?;
            let snap = serde_json::from_slice::<LoadedLedgerSnapshot>(&raw).map_err(|e| {
                FabricError::BadRequest(format!("failed to parse D1 snapshot: {e}"))
            })?;
            let mut shards = snap.shards;
            for (shard_id, cred) in snap.shard_credentials {
                if let Some(shard) = shards.get_mut(&shard_id) {
                    shard.credential.revision = cred.revision;
                    shard.credential.nonce_hex = cred.nonce_hex;
                    shard.credential.ciphertext_hex = cred.ciphertext_hex;
                }
            }
            LedgerState {
                tenant_tokens: snap.tenant_tokens,
                shards,
                pools: snap.pools,
                runs: snap.runs,
                idempotency_index: HashMap::new(),
                outbox: snap.outbox,
                attributions: snap.attributions,
            }
        } else {
            LedgerState::default()
        };

        let mut replayed_wal = 0usize;
        if wal_path.exists() {
            if let Ok(file) = fs::File::open(wal_path) {
                for line in BufReader::new(file).lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if let Ok(entry) = serde_json::from_str::<LedgerWalEntry>(trimmed) {
                        Self::apply_wal_entry(&mut loaded, entry);
                        replayed_wal += 1;
                    }
                }
            }
        }

        for run in loaded.runs.values() {
            if let Some(ref key) = run.idempotency_key {
                loaded
                    .idempotency_index
                    .insert((run.tenant_id.clone(), key.clone()), run.run_id.clone());
            }
        }
        Ok((loaded, replayed_wal))
    }

    pub fn open(data_dir: impl Into<PathBuf>) -> Result<Self, FabricError> {
        let dir = data_dir.into();
        fs::create_dir_all(&dir)
            .map_err(|e| FabricError::BadRequest(format!("failed to create D1 directory: {e}")))?;
        let snapshot_path = dir.join("d1_ledger.json");
        let wal_path = dir.join("d1_wal.jsonl");
        let (loaded, replayed_wal) = Self::load_state_from_disk(&snapshot_path, &wal_path)?;

        Ok(Self {
            state: SharedState::new(loaded),
            snapshot_path: Some(snapshot_path),
            wal_path: Some(wal_path),
            wal_count: Arc::new(AtomicUsize::new(replayed_wal)),
            cf_d1: None,
            cf_write_tx: Arc::new(std::sync::Mutex::new(None)),
        })
    }

    /// Reloads snapshot + WAL from disk when sharing a data directory across processes.
    pub fn sync_from_disk(&self) {
        if let (Some(ref snap), Some(ref wal)) = (&self.snapshot_path, &self.wal_path) {
            if let Ok((loaded, replayed_wal)) = Self::load_state_from_disk(snap, wal) {
                *self.state.write() = loaded;
                self.wal_count.store(replayed_wal, Ordering::Relaxed);
            }
        }
    }

    fn apply_wal_entry(state: &mut LedgerState, entry: LedgerWalEntry) {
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
        }
    }

    fn append_wal_locked(&self, entry: &LedgerWalEntry, state: &LedgerState) {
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

    pub fn compact(&self) {
        let guard = self.state.write();
        self.compact_locked(&guard);
    }

    fn compact_locked(&self, state: &LedgerState) {
        let Some(ref path) = self.snapshot_path else {
            return;
        };
        let shard_credentials = state
            .shards
            .iter()
            .map(|(id, s)| {
                (
                    id.clone(),
                    PersistedCredential {
                        revision: s.credential.revision,
                        nonce_hex: s.credential.nonce_hex.clone(),
                        ciphertext_hex: s.credential.ciphertext_hex.clone(),
                    },
                )
            })
            .collect();
        let snap = PersistedLedgerSnapshot {
            tenant_tokens: &state.tenant_tokens,
            shards: &state.shards,
            shard_credentials,
            pools: &state.pools,
            runs: &state.runs,
            outbox: &state.outbox,
            attributions: &state.attributions,
        };
        let Ok(bytes) = serde_json::to_vec_pretty(&snap) else {
            return;
        };
        let tmp_path =
            path.with_file_name(format!("d1_ledger.json.tmp.{}", Uuid::new_v4().simple()));
        if fs::write(&tmp_path, bytes).is_ok() && fs::rename(&tmp_path, path).is_ok() {
            if let Some(ref wal_path) = self.wal_path {
                let _ = fs::write(wal_path, b"");
            }
            self.wal_count.store(0, Ordering::Relaxed);
        } else {
            let _ = fs::remove_file(&tmp_path);
        }
    }

    /// Crash recovery on startup:
    /// - Runs interrupted mid-flight (`Streaming` / `Finalizing`) move to `Unknown` (never blindly retried).
    /// - Unclaimed `Reserved` / `Dispatched` runs are returned as `(tenant_id, run_id)` to be re-queued.
    pub fn recover_inflight_runs(&self) -> Vec<(String, String)> {
        let mut guard = self.state.write();
        let mut to_requeue = Vec::new();
        let mut dirty = false;

        let run_ids: Vec<String> = guard.runs.keys().cloned().collect();
        for run_id in run_ids {
            if let Some(run) = guard.runs.get_mut(&run_id) {
                if matches!(run.status, RunStatus::Streaming | RunStatus::Finalizing) {
                    run.status = RunStatus::Unknown;
                    run.error_message = Some(
                        "worker restarted while run was in-flight (awaiting reconciliation)"
                            .to_string(),
                    );
                    dirty = true;
                } else if run.attempt_id.is_none()
                    && matches!(run.status, RunStatus::Reserved | RunStatus::Dispatched)
                {
                    run.status = RunStatus::Dispatched;
                    to_requeue.push((run.tenant_id.clone(), run.run_id.clone()));
                    dirty = true;
                }
            }
        }

        if dirty {
            self.compact_locked(&guard);
        }
        to_requeue
    }

    pub fn register_tenant_token(&self, tenant_id: &str, token: &str) {
        let mut guard = self.state.write();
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
        if target.is_terminal() {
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
        self.append_wal_locked(
            &LedgerWalEntry::MarkOutboxDispatched {
                entry_id: entry_id.to_string(),
                run_id: run_id.to_string(),
                status: updated_run.status,
            },
            &guard,
        );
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
        let updated = run.clone();
        self.append_wal_locked(
            &LedgerWalEntry::ClaimExecution {
                run_id: run_id.to_string(),
                attempt_id: attempt_id.clone(),
                status: updated.status,
            },
            &guard,
        );
        Ok((updated, attempt_id))
    }

    /// Adopts an attempt already claimed in Cloudflare D1 by a Worker queue consumer,
    /// or atomically claims an unclaimed `Dispatched` run.
    pub fn adopt_or_claim_execution(
        &self,
        tenant_id: &str,
        run_id: &str,
        preclaimed_attempt_id: Option<&str>,
    ) -> Result<(ExecutionRun, String), FabricError> {
        let Some(att) = preclaimed_attempt_id else {
            return self.claim_execution(tenant_id, run_id);
        };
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
        if run.attempt_id.as_deref() == Some(att) && run.status == RunStatus::Streaming {
            return Ok((run.clone(), att.to_string()));
        }
        if run.attempt_id.is_some() || run.status != RunStatus::Dispatched {
            return Err(FabricError::DuplicateExecutionClaim {
                run_id: run_id.to_string(),
            });
        }
        run.attempt_id = Some(att.to_string());
        run.status = RunStatus::Streaming;
        let updated = run.clone();
        self.append_wal_locked(
            &LedgerWalEntry::ClaimExecution {
                run_id: run_id.to_string(),
                attempt_id: att.to_string(),
                status: updated.status,
            },
            &guard,
        );
        Ok((updated, att.to_string()))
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

        let attribution = AttributionRecord {
            attribution_id: format!("attr_{}", Uuid::new_v4().simple()),
            tenant_id: tenant_id.to_string(),
            run_id: run_id.to_string(),
            pool_id,
            shard_id,
            provider,
            model,
            usage,
            recorded_at: Utc::now(),
        };
        guard.attributions.push(attribution.clone());
        self.append_wal_locked(
            &LedgerWalEntry::CommitTerminalSuccess {
                run: updated_run.clone(),
                attribution,
            },
            &guard,
        );

        Ok(updated_run)
    }

    /// Hydrates `shards`, `workload_pools`, and `tenant_tokens` from Cloudflare D1 on startup
    /// so a freshly started or scaled container has full control-plane state.
    pub async fn hydrate_startup_from_cloudflare(&self) -> Result<usize, FabricError> {
        let Some(ref d1) = self.cf_d1 else {
            return Ok(0);
        };
        let mut loaded_count = 0usize;

        if let Ok(rows) = d1
            .query(
                "SELECT shard_id, tenant_id, provider, max_concurrency, credential_revision, credential_nonce_hex, credential_ciphertext_hex, capabilities_json, provider_config_json, enabled, cooldown_until FROM shards",
                vec![],
            )
            .await
        {
            let mut guard = self.state.write();
            for row in rows {
                if let Some(shard) = parse_shard_row(&row) {
                    guard.shards.insert(shard.shard_id.clone(), shard);
                    loaded_count += 1;
                }
            }
        }

        if let Ok(rows) = d1
            .query(
                "SELECT pool_id, tenant_id, name, required_capabilities_json, supported_models_json, selection_policy, max_pool_concurrency, shard_ids_json FROM workload_pools",
                vec![],
            )
            .await
        {
            let mut guard = self.state.write();
            for row in rows {
                if let Some(pool) = parse_pool_row(&row) {
                    guard.pools.insert(pool.pool_id.clone(), pool);
                    loaded_count += 1;
                }
            }
        }

        Ok(loaded_count)
    }

    /// Hydrates a single run (plus its referenced shard and pool) from Cloudflare D1 if missing locally.
    pub async fn hydrate_run_context_from_cloudflare(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<(), FabricError> {
        let Some(ref d1) = self.cf_d1 else {
            return Ok(());
        };
        let needs_run = {
            let guard = self.state.read();
            !guard.runs.contains_key(run_id)
        };
        let mut target_shard_id: Option<String> = None;
        let mut target_pool_id: Option<String> = None;

        if needs_run {
            let rows = d1
                .query(
                    "SELECT run_id, tenant_id, idempotency_key, model, provider, pool_id, shard_id, lease_id, attempt_id, status, result_manifest_key, usage_json, error_message, created_at, completed_at FROM execution_runs WHERE run_id = ?1 AND tenant_id = ?2",
                    vec![serde_json::json!(run_id), serde_json::json!(tenant_id)],
                )
                .await?;
            if let Some(row) = rows.first() {
                if let Some(run) = parse_run_row(row) {
                    target_shard_id = run.shard_id.clone();
                    target_pool_id = run.pool_id.clone();
                    let mut guard = self.state.write();
                    if let Some(ref key) = run.idempotency_key {
                        guard
                            .idempotency_index
                            .insert((run.tenant_id.clone(), key.clone()), run.run_id.clone());
                    }
                    guard.runs.insert(run.run_id.clone(), run);
                }
            }
        } else {
            let guard = self.state.read();
            if let Some(run) = guard.runs.get(run_id) {
                target_shard_id = run.shard_id.clone();
                target_pool_id = run.pool_id.clone();
            }
        }

        if let Some(ref sid) = target_shard_id {
            let missing_shard = !self.state.read().shards.contains_key(sid);
            if missing_shard {
                let rows = d1
                    .query(
                        "SELECT shard_id, tenant_id, provider, max_concurrency, credential_revision, credential_nonce_hex, credential_ciphertext_hex, capabilities_json, provider_config_json, enabled, cooldown_until FROM shards WHERE shard_id = ?1 AND tenant_id = ?2",
                        vec![serde_json::json!(sid), serde_json::json!(tenant_id)],
                    )
                    .await?;
                if let Some(row) = rows.first() {
                    if let Some(shard) = parse_shard_row(row) {
                        self.state
                            .write()
                            .shards
                            .insert(shard.shard_id.clone(), shard);
                    }
                }
            }
        }

        if let Some(ref pid) = target_pool_id {
            let missing_pool = !self.state.read().pools.contains_key(pid);
            if missing_pool {
                let rows = d1
                    .query(
                        "SELECT pool_id, tenant_id, name, required_capabilities_json, supported_models_json, selection_policy, max_pool_concurrency, shard_ids_json FROM workload_pools WHERE pool_id = ?1 AND tenant_id = ?2",
                        vec![serde_json::json!(pid), serde_json::json!(tenant_id)],
                    )
                    .await?;
                if let Some(row) = rows.first() {
                    if let Some(pool) = parse_pool_row(row) {
                        self.state.write().pools.insert(pool.pool_id.clone(), pool);
                    }
                }
            }
        }

        Ok(())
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
            self.append_wal_locked(
                &LedgerWalEntry::EnsureDispatchedUnclaimed {
                    run_id: run_id.to_string(),
                },
                &guard,
            );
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

fn wal_entry_to_d1_sql(entry: &LedgerWalEntry) -> Vec<(String, Vec<serde_json::Value>)> {
    use serde_json::json;
    match entry {
        LedgerWalEntry::RegisterTenantToken { tenant_id, token } => {
            let hash = sha256_hex(token.as_bytes());
            vec![(
                "INSERT OR REPLACE INTO tenant_tokens (token_hash, tenant_id) VALUES (?1, ?2)"
                    .to_string(),
                vec![json!(hash), json!(tenant_id)],
            )]
        }
        LedgerWalEntry::UpsertShard { shard, cred } => {
            let caps =
                serde_json::to_string(&shard.model_evidence).unwrap_or_else(|_| "{}".to_string());
            let cfg_json =
                serde_json::to_string(&shard.provider_config).unwrap_or_else(|_| "{}".to_string());
            let cooldown = shard.cooldown_until.map(|t| t.to_rfc3339());
            let enabled = !matches!(
                shard.availability,
                crate::domain::types::ShardAvailability::Revoked
            );
            vec![(
                "INSERT OR REPLACE INTO shards (shard_id, tenant_id, provider, max_concurrency, credential_revision, credential_nonce_hex, credential_ciphertext_hex, capabilities_json, provider_config_json, enabled, cooldown_until) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)".to_string(),
                vec![
                    json!(shard.shard_id),
                    json!(shard.tenant_id),
                    json!(shard.provider),
                    json!(shard.max_concurrency),
                    json!(cred.revision),
                    json!(cred.nonce_hex),
                    json!(cred.ciphertext_hex),
                    json!(caps),
                    json!(cfg_json),
                    json!(if enabled { 1 } else { 0 }),
                    json!(cooldown),
                ],
            )]
        }
        LedgerWalEntry::UpsertPool { pool } => {
            let shard_ids = serde_json::to_string(&pool.shard_ids).unwrap_or_else(|_| "[]".to_string());
            let req_caps = serde_json::to_string(&pool.required_capabilities)
                .unwrap_or_else(|_| "[]".to_string());
            let models =
                serde_json::to_string(&pool.supported_models).unwrap_or_else(|_| "[]".to_string());
            vec![(
                "INSERT OR REPLACE INTO workload_pools (pool_id, tenant_id, name, required_capabilities_json, supported_models_json, selection_policy, max_pool_concurrency, shard_ids_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)".to_string(),
                vec![
                    json!(pool.pool_id),
                    json!(pool.tenant_id),
                    json!(pool.name),
                    json!(req_caps),
                    json!(models),
                    json!(pool.policy),
                    json!(pool.max_pool_concurrency),
                    json!(shard_ids),
                ],
            )]
        }
        LedgerWalEntry::CreateRun { run } => vec![(
            "INSERT OR IGNORE INTO execution_runs (run_id, tenant_id, idempotency_key, model, provider, pool_id, shard_id, lease_id, attempt_id, status, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)".to_string(),
            vec![
                json!(run.run_id),
                json!(run.tenant_id),
                json!(run.idempotency_key),
                json!(run.model),
                json!(run.provider),
                json!(run.pool_id),
                json!(run.shard_id),
                json!(run.lease_id),
                json!(run.attempt_id),
                json!(run.status),
                json!(run.created_at.to_rfc3339()),
            ],
        )],
        LedgerWalEntry::TransitionRunStatus {
            run_id,
            status,
            error_message,
            completed_at,
        } => vec![(
            "UPDATE execution_runs SET status = ?1, error_message = ?2, completed_at = ?3 WHERE run_id = ?4".to_string(),
            vec![
                json!(status),
                json!(error_message),
                json!(completed_at.map(|t| t.to_rfc3339())),
                json!(run_id),
            ],
        )],
        LedgerWalEntry::CommitReservationAndOutbox { run, outbox } => vec![
            (
                "UPDATE execution_runs SET pool_id = ?1, shard_id = ?2, lease_id = ?3, provider = ?4, status = ?5 WHERE run_id = ?6".to_string(),
                vec![
                    json!(run.pool_id),
                    json!(run.shard_id),
                    json!(run.lease_id),
                    json!(run.provider),
                    json!(run.status),
                    json!(run.run_id),
                ],
            ),
            (
                "INSERT OR IGNORE INTO outbox_dispatch (entry_id, run_id, tenant_id, dispatched, created_at) VALUES (?1, ?2, ?3, 0, ?4)".to_string(),
                vec![
                    json!(outbox.entry_id),
                    json!(outbox.run_id),
                    json!(outbox.tenant_id),
                    json!(outbox.created_at.to_rfc3339()),
                ],
            ),
        ],
        LedgerWalEntry::MarkOutboxDispatched {
            entry_id,
            run_id,
            status,
        } => vec![
            (
                "UPDATE outbox_dispatch SET dispatched = 1 WHERE entry_id = ?1".to_string(),
                vec![json!(entry_id)],
            ),
            (
                "UPDATE execution_runs SET status = ?1 WHERE run_id = ?2".to_string(),
                vec![json!(status), json!(run_id)],
            ),
        ],
        LedgerWalEntry::ClaimExecution {
            run_id,
            attempt_id,
            status,
        } => vec![(
            "UPDATE execution_runs SET attempt_id = ?1, status = ?2, heartbeat_at = ?3 WHERE run_id = ?4".to_string(),
            vec![
                json!(attempt_id),
                json!(status),
                json!(Utc::now().to_rfc3339()),
                json!(run_id),
            ],
        )],
        LedgerWalEntry::CommitTerminalSuccess { run, attribution } => {
            let usage_str = serde_json::to_string(&attribution.usage).unwrap_or_else(|_| "{}".to_string());
            vec![
                (
                    "UPDATE execution_runs SET status = ?1, result_manifest_key = ?2, usage_json = ?3, completed_at = ?4 WHERE run_id = ?5".to_string(),
                    vec![
                        json!(run.status),
                        json!(run.result_manifest_key),
                        json!(usage_str),
                        json!(run.completed_at.map(|t| t.to_rfc3339())),
                        json!(run.run_id),
                    ],
                ),
                (
                    "INSERT OR IGNORE INTO attributions (attribution_id, tenant_id, run_id, pool_id, shard_id, provider, model, usage_json, recorded_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)".to_string(),
                    vec![
                        json!(attribution.attribution_id),
                        json!(attribution.tenant_id),
                        json!(attribution.run_id),
                        json!(attribution.pool_id),
                        json!(attribution.shard_id),
                        json!(attribution.provider),
                        json!(attribution.model),
                        json!(usage_str),
                        json!(attribution.recorded_at.to_rfc3339()),
                    ],
                ),
            ]
        }
        LedgerWalEntry::EnsureDispatchedUnclaimed { run_id } => vec![(
            "UPDATE execution_runs SET status = 'Dispatched' WHERE run_id = ?1".to_string(),
            vec![json!(run_id)],
        )],
    }
}

fn parse_shard_row(row: &serde_json::Value) -> Option<Shard> {
    let shard_id = row.get("shard_id")?.as_str()?.to_string();
    let tenant_id = row.get("tenant_id")?.as_str()?.to_string();
    let provider: ProviderKind = serde_json::from_value(row.get("provider")?.clone()).ok()?;
    let max_concurrency = row
        .get("max_concurrency")
        .and_then(|v| v.as_u64())
        .unwrap_or(4) as usize;
    let revision = row
        .get("credential_revision")
        .and_then(|v| v.as_u64())
        .unwrap_or(1) as u32;
    let nonce_hex = row.get("credential_nonce_hex")?.as_str()?.to_string();
    let ciphertext_hex = row.get("credential_ciphertext_hex")?.as_str()?.to_string();
    let model_evidence: HashMap<String, ModelEvidence> = row
        .get("capabilities_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let provider_config: HashMap<String, String> = row
        .get("provider_config_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let enabled = row.get("enabled").and_then(|v| v.as_i64()).unwrap_or(1) != 0;
    let cooldown_until = row
        .get("cooldown_until")
        .and_then(|v| v.as_str())
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let availability = if !enabled {
        ShardAvailability::Revoked
    } else if let Some(until) = cooldown_until {
        if until > Utc::now() {
            ShardAvailability::Cooldown
        } else {
            ShardAvailability::Eligible
        }
    } else {
        ShardAvailability::Eligible
    };
    Some(Shard {
        shard_id,
        tenant_id,
        provider,
        credential: EncryptedCredential {
            revision,
            nonce_hex,
            ciphertext_hex,
        },
        model_evidence,
        availability,
        cooldown_until,
        max_concurrency,
        active_leases: Default::default(),
        failure_history: Vec::new(),
        provider_config,
    })
}

fn parse_pool_row(row: &serde_json::Value) -> Option<WorkloadPool> {
    let pool_id = row.get("pool_id")?.as_str()?.to_string();
    let tenant_id = row.get("tenant_id")?.as_str()?.to_string();
    let name = row.get("name")?.as_str()?.to_string();
    let policy: SelectionPolicy =
        serde_json::from_value(row.get("selection_policy")?.clone()).ok()?;
    let shard_ids: Vec<String> = row
        .get("shard_ids_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let required_capabilities: std::collections::BTreeSet<Capability> = row
        .get("required_capabilities_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let supported_models: std::collections::BTreeSet<String> = row
        .get("supported_models_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let max_pool_concurrency = row
        .get("max_pool_concurrency")
        .and_then(|v| v.as_u64())
        .unwrap_or(16) as usize;
    Some(WorkloadPool {
        pool_id,
        tenant_id,
        name,
        required_capabilities,
        supported_models,
        shard_ids,
        policy,
        max_pool_concurrency,
    })
}

fn parse_run_row(row: &serde_json::Value) -> Option<ExecutionRun> {
    let run_id = row.get("run_id")?.as_str()?.to_string();
    let tenant_id = row.get("tenant_id")?.as_str()?.to_string();
    let model = row.get("model")?.as_str()?.to_string();
    let status: RunStatus = serde_json::from_value(row.get("status")?.clone()).ok()?;
    let provider: Option<ProviderKind> = row
        .get("provider")
        .filter(|v| !v.is_null())
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    let created_at = row
        .get("created_at")
        .and_then(|v| v.as_str())
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(Utc::now);
    let completed_at = row
        .get("completed_at")
        .and_then(|v| v.as_str())
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let usage: Option<UsageRecord> = row
        .get("usage_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok());
    Some(ExecutionRun {
        run_id,
        tenant_id,
        idempotency_key: row
            .get("idempotency_key")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        pool_id: row
            .get("pool_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        shard_id: row
            .get("shard_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        lease_id: row
            .get("lease_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        provider,
        model,
        required_capabilities: Vec::new(),
        status,
        attempt_id: row
            .get("attempt_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        result_manifest_key: row
            .get("result_manifest_key")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        usage,
        error_message: row
            .get("error_message")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        created_at,
        completed_at,
    })
}
