// [LAYER: INFRASTRUCTURE]
//! Synchronous coherence primitives shared by `R2ObjectStore`:
//! 1. Dedicated OS thread Tokio bridge (`run_cf_blocking`) safe inside any caller runtime.
//! 2. Cross-process advisory lockfile (`DiskFileLock`) with bounded wait and stale-lock recovery.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::domain::types::FabricError;
use crate::infrastructure::cloudflare::CasPutOutcome;
use crate::infrastructure::CloudflareR2Client;

/// RAII cross-process lockfile guard. Deletes the lockfile only if its ownership token matches.
pub struct DiskFileLock {
    path: PathBuf,
    token: String,
}

impl Drop for DiskFileLock {
    fn drop(&mut self) {
        if let Ok(contents) = fs::read_to_string(&self.path) {
            if contents.trim() == self.token {
                let _ = fs::remove_file(&self.path);
            }
        }
    }
}

std::thread_local! {
    static IN_CF_BRIDGE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

type CfRuntimeJob = Box<dyn FnOnce(&tokio::runtime::Runtime) + Send + 'static>;
type CfWorkerPool = Result<
    (
        Vec<std::sync::mpsc::Sender<CfRuntimeJob>>,
        std::sync::atomic::AtomicUsize,
    ),
    String,
>;
pub(crate) type CfStaleCheckResult = Option<(String, Option<Vec<u8>>)>;

/// Executes any Cloudflare async future on a single dedicated background Tokio OS thread
/// so synchronous storage/coordination traits never panic inside `#[tokio::test]` or
/// single-threaded runtimes. Re-entrant calls inside a bridge worker execute on a one-off
/// OS thread instead of self-deadlocking the pooled slot.
pub(crate) fn run_on_cf_bridge<F, Fut, T>(f: F) -> Result<T, FabricError>
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<T, FabricError>> + 'static,
    T: Send + 'static,
{
    if IN_CF_BRIDGE.with(|flag| flag.get()) {
        return std::thread::Builder::new()
            .name("r2-cf-reentrant".to_string())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| {
                        FabricError::Internal(format!("reentrant runtime init failed: {e}"))
                    })?;
                rt.block_on(f())
            })
            .map_err(|e| FabricError::Internal(format!("spawn r2-cf-reentrant failed: {e}")))?
            .join()
            .map_err(|_| FabricError::Internal("r2-cf-reentrant thread panicked".to_string()))?;
    }
    static POOL: std::sync::OnceLock<CfWorkerPool> = std::sync::OnceLock::new();
    let pool_res = POOL.get_or_init(|| {
        const WORKERS: usize = 4;
        let mut senders = Vec::with_capacity(WORKERS);
        for idx in 0..WORKERS {
            let (tx, rx) = std::sync::mpsc::channel::<CfRuntimeJob>();
            std::thread::Builder::new()
                .name(format!("r2-cf-sync-bridge-{idx}"))
                .spawn(move || {
                    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    else {
                        return;
                    };
                    IN_CF_BRIDGE.with(|flag| flag.set(true));
                    while let Ok(job) = rx.recv() {
                        job(&rt);
                    }
                    IN_CF_BRIDGE.with(|flag| flag.set(false));
                })
                .map_err(|e| format!("spawn r2-cf-sync-bridge-{idx} failed: {e}"))?;
            senders.push(tx);
        }
        Ok((senders, std::sync::atomic::AtomicUsize::new(0)))
    });
    let (senders, next) = pool_res
        .as_ref()
        .map_err(|e| FabricError::Internal(e.clone()))?;
    let slot = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % senders.len();
    let tx = &senders[slot];
    let (res_tx, res_rx) = std::sync::mpsc::sync_channel(1);
    tx.send(Box::new(move |rt| {
        let _ = res_tx.send(rt.block_on(f()));
    }))
    .map_err(|_| FabricError::Internal("r2-cf-sync-bridge disconnected".to_string()))?;
    res_rx
        .recv()
        .map_err(|_| FabricError::Internal("r2-cf-sync-bridge failed".to_string()))?
}

/// Executes an async `CloudflareR2Client` future on the shared Cloudflare sync bridge thread.
pub(crate) fn run_cf_blocking<F, Fut, T>(
    cf: &Arc<CloudflareR2Client>,
    f: F,
) -> Result<T, FabricError>
where
    F: FnOnce(Arc<CloudflareR2Client>) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<T, FabricError>> + 'static,
    T: Send + 'static,
{
    let client = Arc::clone(cf);
    run_on_cf_bridge(move || f(client))
}

/// Acquires a cross-process advisory lockfile with stale-lock (>15s) recovery.
pub(crate) fn acquire_lock_at(
    lock_path: PathBuf,
    lock_key: &str,
) -> Result<DiskFileLock, FabricError> {
    if let Some(parent) = lock_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    for attempt in 0..200 {
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_path)
        {
            Ok(mut file) => {
                use std::io::Write;
                let token = format!(
                    "pid={}:tok={}",
                    std::process::id(),
                    uuid::Uuid::new_v4().simple()
                );
                let _ = write!(file, "{token}");
                let _ = file.flush();
                return Ok(DiskFileLock {
                    path: lock_path,
                    token,
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if let Ok(meta) = fs::metadata(&lock_path) {
                    if let Ok(modified) = meta.modified() {
                        if modified.elapsed().is_ok_and(|d| d.as_secs() > 15) {
                            let _ = fs::remove_file(&lock_path);
                            continue;
                        }
                    }
                }
                if attempt == 199 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err(_) => break,
        }
    }
    Err(FabricError::Internal(format!(
        "timed out waiting for cross-process lock '{lock_key}'"
    )))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct R2LeaseRecord {
    owner: String,
    expires_at_ms: i64,
}

/// Atomically writes `data` to Cloudflare R2 (unconditional, `If-None-Match: *` when
/// `if_absent` is true, or `If-Match: <etag>` when `expected_etag` is `Some`).
pub(crate) fn cf_put_cas_blocking(
    cf: &Arc<CloudflareR2Client>,
    key: String,
    data: Vec<u8>,
    ctype: &'static str,
    expected_etag: Option<String>,
    if_absent: bool,
) -> Result<Option<String>, FabricError> {
    run_cf_blocking(cf, move |c| async move {
        let outcome = c
            .put_object_conditional(&key, data, ctype, expected_etag.as_deref(), if_absent)
            .await?;
        match outcome {
            CasPutOutcome::Committed(Some(etag)) => Ok(Some(etag)),
            CasPutOutcome::Committed(None) => c.head_object_etag(&key).await,
            CasPutOutcome::Conflict => Err(FabricError::Conflict(format!(
                "Cloudflare R2 conditional write precondition failed for '{key}'"
            ))),
        }
    })
}

/// Checks remote Cloudflare R2 ETag and downloads updated bytes atomically with the body's own ETag.
pub(crate) fn cf_head_and_fetch_if_stale(
    cf: &Arc<CloudflareR2Client>,
    key: String,
    known_etag: Option<String>,
) -> Result<CfStaleCheckResult, FabricError> {
    run_cf_blocking(cf, move |c| async move {
        let Some(head_etag) = c.head_object_etag(&key).await? else {
            return Ok(None);
        };
        if known_etag.as_deref() == Some(head_etag.as_str()) {
            return Ok(Some((head_etag, None)));
        }
        match c.get_object_with_etag(&key).await? {
            Some((bytes, get_etag)) => Ok(Some((get_etag.unwrap_or(head_etag), Some(bytes)))),
            None => Ok(None),
        }
    })
}

/// Acquires an exclusive distributed lease directly on Cloudflare R2 using `If-None-Match: *`
/// and stale-lease takeover via `If-Match: <etag>` matched to the fetched body's ETag.
pub(crate) fn cf_acquire_lease_blocking(
    cf: &Arc<CloudflareR2Client>,
    lock_key: String,
    owner: String,
    ttl_ms: u64,
) -> Result<bool, FabricError> {
    run_cf_blocking(cf, move |c| async move {
        let now_ms = chrono::Utc::now().timestamp_millis();
        let rec = R2LeaseRecord {
            owner: owner.clone(),
            expires_at_ms: now_ms.saturating_add(ttl_ms.max(250) as i64),
        };
        let body = serde_json::to_vec(&rec)
            .map_err(|e| FabricError::Internal(format!("serialize lease failed: {e}")))?;
        match c
            .put_object_conditional(&lock_key, body.clone(), "application/json", None, true)
            .await?
        {
            CasPutOutcome::Committed(_) => return Ok(true),
            CasPutOutcome::Conflict => {}
        }
        let Some((existing_bytes, maybe_etag)) = c.get_object_with_etag(&lock_key).await? else {
            let retry = c
                .put_object_conditional(&lock_key, body, "application/json", None, true)
                .await?;
            return Ok(matches!(retry, CasPutOutcome::Committed(_)));
        };
        let Some(etag) = maybe_etag else {
            return Ok(false);
        };
        if let Ok(existing) = serde_json::from_slice::<R2LeaseRecord>(&existing_bytes) {
            if existing.owner == owner || existing.expires_at_ms <= now_ms {
                let takeover = c
                    .put_object_conditional(&lock_key, body, "application/json", Some(&etag), false)
                    .await?;
                return Ok(matches!(takeover, CasPutOutcome::Committed(_)));
            }
        }
        Ok(false)
    })
}

/// Releases a Cloudflare R2 distributed lease atomically using conditional tombstone CAS (`If-Match`)
/// matched to the fetched body's ETag so a stalled lease holder cannot delete a new owner's lease.
pub(crate) fn cf_release_lease_blocking(
    cf: &Arc<CloudflareR2Client>,
    lock_key: String,
    owner: String,
) -> Result<(), FabricError> {
    run_cf_blocking(cf, move |c| async move {
        let Some((bytes, maybe_etag)) = c.get_object_with_etag(&lock_key).await? else {
            return Ok(());
        };
        let Some(etag) = maybe_etag else {
            return Ok(());
        };
        if let Ok(existing) = serde_json::from_slice::<R2LeaseRecord>(&bytes) {
            if existing.owner == owner {
                let tombstone = serde_json::to_vec(&R2LeaseRecord {
                    owner,
                    expires_at_ms: 0,
                })
                .map_err(|e| {
                    FabricError::Internal(format!("serialize lease tombstone failed: {e}"))
                })?;
                let _ = c
                    .put_object_conditional(
                        &lock_key,
                        tombstone,
                        "application/json",
                        Some(&etag),
                        false,
                    )
                    .await?;
            }
        }
        Ok(())
    })
}

/// Atomically writes `data` to `target` only if it does not already exist on disk.
/// Returns `true` if created, `false` if already present.
pub(crate) fn write_new_file_exclusive(target: &std::path::Path, data: &[u8]) -> bool {
    if target.is_file() {
        return false;
    }
    if let Some(parent) = target.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp_name = format!(
        "{}.tmp.{}",
        target.file_name().and_then(|n| n.to_str()).unwrap_or("obj"),
        uuid::Uuid::new_v4().simple()
    );
    let tmp_path = target.with_file_name(tmp_name);
    if fs::write(&tmp_path, data).is_ok() {
        let created = match fs::hard_link(&tmp_path, target) {
            Ok(()) => true,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => false,
            Err(_) => {
                use std::io::Write;
                match fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(target)
                {
                    Ok(mut f) => f.write_all(data).is_ok(),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => false,
                    Err(_) => false,
                }
            }
        };
        let _ = fs::remove_file(&tmp_path);
        return created;
    }
    let _ = fs::remove_file(&tmp_path);
    false
}

/// Recursively collects persisted object keys matching `prefix` beneath `root`.
pub(crate) fn collect_keys_under_prefix(
    root: &std::path::Path,
    dir: &std::path::Path,
    prefix: &str,
    out: &mut std::collections::BTreeSet<String>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_keys_under_prefix(root, &path, prefix, out);
        } else if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.contains(".tmp.") {
                    continue;
                }
            }
            if let Ok(rel) = path.strip_prefix(root) {
                let key = rel
                    .components()
                    .filter_map(|c| match c {
                        std::path::Component::Normal(os) => os.to_str(),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("/");
                if key.starts_with(prefix) {
                    out.insert(key);
                }
            }
        }
    }
}
