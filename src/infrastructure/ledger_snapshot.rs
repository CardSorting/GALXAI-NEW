// [LAYER: INFRASTRUCTURE]
//! Disk snapshot loading, WAL replay, atomic compaction, and crash recovery for `D1Ledger`.

use chrono::Utc;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct SequencedWalRecord {
    pub seq: u64,
    pub entry: LedgerWalEntry,
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum WalRecordLine {
    Sequenced(SequencedWalRecord),
    Legacy(LedgerWalEntry),
}

pub(crate) mod tuple_key_map {
    use serde::de::{MapAccess, SeqAccess, Visitor};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::HashMap;
    use std::fmt;
    use std::marker::PhantomData;

    pub fn serialize<S, V>(
        map: &HashMap<(String, String), V>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
        V: Serialize,
    {
        let entries: Vec<((&str, &str), &V)> = map
            .iter()
            .map(|((k0, k1), v)| ((k0.as_str(), k1.as_str()), v))
            .collect();
        entries.serialize(serializer)
    }

    pub fn deserialize<'de, D, V>(deserializer: D) -> Result<HashMap<(String, String), V>, D::Error>
    where
        D: Deserializer<'de>,
        V: Deserialize<'de>,
    {
        struct TupleMapVisitor<V>(PhantomData<V>);

        impl<'de, V: Deserialize<'de>> Visitor<'de> for TupleMapVisitor<V> {
            type Value = HashMap<(String, String), V>;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a sequence of ((string, string), value) pairs or a map")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut out = HashMap::new();
                while let Some((k, v)) = seq.next_element::<((String, String), V)>()? {
                    out.insert(k, v);
                }
                Ok(out)
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut out = HashMap::new();
                while let Some((k, v)) = map.next_entry::<String, V>()? {
                    if let Some((k0, k1)) = k.split_once('\u{1f}').or_else(|| k.split_once(':')) {
                        out.insert((k0.to_string(), k1.to_string()), v);
                    }
                }
                Ok(out)
            }
        }

        deserializer.deserialize_any(TupleMapVisitor(PhantomData))
    }
}

use crate::domain::types::{FabricError, RunStatus};
use crate::infrastructure::r2_coherence::{acquire_lock_at, DiskFileLock};
use crate::ledger::{
    D1Ledger, LedgerState, LedgerWalEntry, LoadedLedgerSnapshot, PersistedCredential,
    PersistedLedgerSnapshot,
};
use crate::plumbing::sync::SharedState;

fn read_seq_file(seq_path: &Path) -> u64 {
    fs::read_to_string(seq_path)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn write_seq_file(seq_path: &Path, seq: u64) {
    let _ = fs::write(seq_path, seq.to_string());
}

impl D1Ledger {
    fn lock_disk(&self) -> Option<DiskFileLock> {
        let lock_path = self.wal_path.as_ref()?.with_file_name("d1.lock");
        acquire_lock_at(lock_path, "d1_ledger").ok()
    }

    pub(crate) fn load_state_from_disk(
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
                tier_assignments: snap.tier_assignments,
                tenant_daily_usage: snap.tenant_daily_usage,
                shard_quotas: snap.shard_quotas,
                platform_accounts: snap.platform_accounts,
                platform_tenants: snap.platform_tenants,
                platform_api_tokens: snap.platform_api_tokens,
                platform_audit_log: snap.platform_audit_log,
                auth_login_failures: HashMap::new(),
                inflight_quota_runs: HashMap::new(),
                last_applied_seq: snap.compacted_seq,
                compacted_seq: snap.compacted_seq,
            }
        } else {
            LedgerState::default()
        };

        let mut replayed_wal = 0usize;
        if wal_path.exists() {
            if let Ok(raw_wal) = fs::read(wal_path) {
                let complete_slice = match raw_wal.iter().rposition(|&b| b == b'\n') {
                    Some(pos) => &raw_wal[..=pos],
                    None => &[][..],
                };
                for raw_line in complete_slice.split(|&b| b == b'\n') {
                    let Ok(line) = std::str::from_utf8(raw_line) else {
                        continue;
                    };
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    match serde_json::from_str::<WalRecordLine>(trimmed) {
                        Ok(WalRecordLine::Sequenced(rec)) => {
                            if rec.seq <= loaded.compacted_seq {
                                continue;
                            }
                            Self::apply_wal_entry(&mut loaded, rec.entry);
                            loaded.last_applied_seq = loaded.last_applied_seq.max(rec.seq);
                            replayed_wal += 1;
                        }
                        Ok(WalRecordLine::Legacy(entry)) => {
                            if loaded.compacted_seq == 0 {
                                Self::apply_wal_entry(&mut loaded, entry);
                                replayed_wal += 1;
                            }
                        }
                        Err(_) => {}
                    }
                }
            }
        }

        for run in loaded.runs.values() {
            if !matches!(run.status, RunStatus::Rejected | RunStatus::Unavailable) {
                if let Some(ref key) = run.idempotency_key {
                    let skey = Self::scoped_idempotency_key(
                        run.application_id.as_deref(),
                        run.tenant_application_id.as_deref(),
                        key,
                    );
                    loaded
                        .idempotency_index
                        .insert((run.tenant_id.clone(), skey), run.run_id.clone());
                }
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
        let seq_path = dir.join("d1_wal.seq");
        let _lock = acquire_lock_at(dir.join("d1.lock"), "d1_ledger").ok();
        let (mut loaded, replayed_wal) = Self::load_state_from_disk(&snapshot_path, &wal_path)?;
        let disk_seq = read_seq_file(&seq_path);
        if disk_seq > loaded.last_applied_seq {
            loaded.last_applied_seq = disk_seq;
        } else if loaded.last_applied_seq > disk_seq {
            write_seq_file(&seq_path, loaded.last_applied_seq);
        }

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
            let _lock = self.lock_disk();
            let disk_seq = read_seq_file(&wal.with_file_name("d1_wal.seq"));
            let should_reload = {
                let g = self.state.read();
                disk_seq == 0 || disk_seq != g.last_applied_seq
            };
            if should_reload {
                if let Ok((mut loaded, replayed_wal)) = Self::load_state_from_disk(snap, wal) {
                    loaded.last_applied_seq = loaded.last_applied_seq.max(disk_seq);
                    *self.state.write() = loaded;
                    self.wal_count.store(replayed_wal, Ordering::Relaxed);
                }
            }
        }
    }

    pub(crate) fn write_wal_record_locked(
        &self,
        entry: &LedgerWalEntry,
        state: &mut LedgerState,
        compaction_threshold: usize,
    ) {
        let Some(ref wal_path) = self.wal_path else {
            return;
        };
        let _lock = self.lock_disk();
        let seq_path = wal_path.with_file_name("d1_wal.seq");
        let disk_seq = read_seq_file(&seq_path);
        if disk_seq > state.last_applied_seq {
            if let Some(ref snap) = self.snapshot_path {
                if let Ok((mut synced, _)) = Self::load_state_from_disk(snap, wal_path) {
                    Self::apply_wal_entry(&mut synced, entry.clone());
                    synced.last_applied_seq = synced.last_applied_seq.max(disk_seq);
                    *state = synced;
                }
            }
        }
        let next_seq = disk_seq.max(state.last_applied_seq).saturating_add(1);
        let rec = SequencedWalRecord {
            seq: next_seq,
            entry: entry.clone(),
        };
        if let Ok(line) = serde_json::to_string(&rec) {
            if let Ok(mut f) = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(wal_path)
            {
                let _ = writeln!(f, "{line}");
                let _ = f.flush();
                write_seq_file(&seq_path, next_seq);
                state.last_applied_seq = next_seq;
            }
        }
        if self.wal_count.fetch_add(1, Ordering::Relaxed) + 1 >= compaction_threshold {
            self.compact_holding_lock(state);
        }
    }

    pub fn compact(&self) {
        let mut guard = self.state.write();
        self.compact_locked(&mut guard);
    }

    pub(crate) fn compact_locked(&self, state: &mut LedgerState) {
        let _lock = self.lock_disk();
        self.compact_holding_lock(state);
    }

    fn compact_holding_lock(&self, state: &mut LedgerState) {
        let Some(ref path) = self.snapshot_path else {
            return;
        };
        if let Some(ref wal_path) = self.wal_path {
            let disk_seq = read_seq_file(&wal_path.with_file_name("d1_wal.seq"));
            if disk_seq > state.last_applied_seq {
                if let Ok((mut synced, _)) = Self::load_state_from_disk(path, wal_path) {
                    synced.last_applied_seq = synced.last_applied_seq.max(disk_seq);
                    *state = synced;
                }
            }
        }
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
            tier_assignments: &state.tier_assignments,
            tenant_daily_usage: &state.tenant_daily_usage,
            shard_quotas: &state.shard_quotas,
            platform_accounts: &state.platform_accounts,
            platform_tenants: &state.platform_tenants,
            platform_api_tokens: &state.platform_api_tokens,
            platform_audit_log: &state.platform_audit_log,
            compacted_seq: state.last_applied_seq,
        };
        let Ok(bytes) = serde_json::to_vec_pretty(&snap) else {
            return;
        };
        let tmp_path =
            path.with_file_name(format!("d1_ledger.json.tmp.{}", Uuid::new_v4().simple()));
        let wrote_synced = fs::File::create(&tmp_path)
            .and_then(|mut f| {
                f.write_all(&bytes)?;
                f.sync_data()
            })
            .is_ok();
        if wrote_synced && fs::rename(&tmp_path, path).is_ok() {
            if let Some(ref wal_path) = self.wal_path {
                if let Err(err) = fs::write(wal_path, b"") {
                    eprintln!("WARN: D1 WAL truncation failed during compaction: {err}");
                    return;
                }
            }
            state.compacted_seq = state.last_applied_seq;
            self.wal_count.store(0, Ordering::Relaxed);
        } else {
            let _ = fs::remove_file(&tmp_path);
        }
    }

    /// Crash recovery on startup:
    /// - Runs interrupted mid-flight (`Streaming` / `Finalizing` / `Reconciling`) move to `Unknown`.
    /// - Unclaimed `Reserved` / `Dispatched` runs are returned as `(tenant_id, run_id)` to re-queue.
    pub fn recover_inflight_runs(&self) -> Vec<(String, String)> {
        let mut guard = self.state.write();
        let mut to_requeue = Vec::new();
        let mut dirty = false;

        let mut stale_leases: Vec<String> = Vec::new();
        let mut requeued_ids: Vec<(String, String)> = Vec::new();
        let mut invalidated_idempotency: Vec<(String, String)> = Vec::new();
        let now = Utc::now();
        let run_ids: Vec<String> = guard.runs.keys().cloned().collect();
        for run_id in run_ids {
            if let Some(run) = guard.runs.get_mut(&run_id) {
                if matches!(
                    run.status,
                    RunStatus::Streaming | RunStatus::Finalizing | RunStatus::Reconciling
                ) {
                    run.status = RunStatus::Unknown;
                    run.error_message = Some(
                        "worker restarted while run was in-flight (awaiting reconciliation)"
                            .to_string(),
                    );
                    if let Some(ref lid) = run.lease_id {
                        stale_leases.push(lid.clone());
                    }
                    dirty = true;
                } else if run.attempt_id.is_none()
                    && matches!(run.status, RunStatus::Reserved | RunStatus::Dispatched)
                {
                    run.status = RunStatus::Dispatched;
                    to_requeue.push((run.tenant_id.clone(), run.run_id.clone()));
                    requeued_ids.push((run.tenant_id.clone(), run.run_id.clone()));
                    dirty = true;
                } else if matches!(
                    run.status,
                    RunStatus::Created | RunStatus::Validating | RunStatus::Routing
                ) {
                    run.status = RunStatus::Rejected;
                    run.completed_at.get_or_insert(now);
                    run.error_message = Some(
                        "worker restarted before run reservation could be committed".to_string(),
                    );
                    if let Some(key) = run.idempotency_key.take() {
                        let skey = Self::scoped_idempotency_key(
                            run.application_id.as_deref(),
                            run.tenant_application_id.as_deref(),
                            &key,
                        );
                        invalidated_idempotency.push((run.tenant_id.clone(), skey));
                    }
                    dirty = true;
                } else if run.status.is_terminal() || run.status == RunStatus::Unknown {
                    if let Some(ref lid) = run.lease_id {
                        stale_leases.push(lid.clone());
                    }
                }
            }
        }

        if !requeued_ids.is_empty() {
            for entry in &mut guard.outbox {
                if !entry.dispatched
                    && requeued_ids
                        .iter()
                        .any(|(t, r)| entry.tenant_id == *t && entry.run_id == *r)
                {
                    entry.dispatched = true;
                    dirty = true;
                }
            }
        }

        for pair in invalidated_idempotency {
            guard.idempotency_index.remove(&pair);
        }

        if !stale_leases.is_empty() {
            for shard in guard.shards.values_mut() {
                for lid in &stale_leases {
                    if shard.active_leases.remove(lid) {
                        dirty = true;
                    }
                }
            }
        }

        if dirty {
            self.compact_locked(&mut guard);
        }
        to_requeue
    }
}
