// [LAYER: INFRASTRUCTURE]
use chrono::Utc;
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

use crate::domain::types::{
    ChatMessage, FabricError, NormalizedResult, ProviderKind, ResultManifest, RunEvent, RunStatus,
    UsageRecord,
};
use crate::infrastructure::r2_coherence::{
    acquire_lock_at, cf_acquire_lease_blocking, cf_head_and_fetch_if_stale, cf_put_cas_blocking,
    cf_release_lease_blocking, collect_keys_under_prefix, run_cf_blocking,
    write_new_file_exclusive,
};
use crate::infrastructure::CloudflareR2Client;
pub use crate::infrastructure::DiskFileLock;
use crate::plumbing::crypto::sha256_hex;
use crate::plumbing::sync::SharedState;

/// R2 Object Store abstraction representing Cloudflare R2 with strong read-after-write
/// consistency and conditional write semantics (`put_if_absent`).
/// When opened with a `root_dir`, all writes and deletes are atomically persisted to disk.
type CfR2WriteSender =
    Arc<std::sync::Mutex<Option<tokio::sync::mpsc::Sender<(String, Vec<u8>, bool)>>>>;

#[derive(Clone, Default)]
pub struct R2ObjectStore {
    pub(crate) objects: SharedState<HashMap<String, Vec<u8>>>,
    pub(crate) cf_etags: SharedState<HashMap<String, String>>,
    pub(crate) root_dir: Option<PathBuf>,
    pub(crate) cf_r2: Option<Arc<CloudflareR2Client>>,
    cf_write_tx: CfR2WriteSender,
    selective_cas_min_bytes: Option<usize>,
}

impl R2ObjectStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(root_dir: impl Into<PathBuf>) -> Result<Self, FabricError> {
        let dir = root_dir.into();
        fs::create_dir_all(&dir)
            .map_err(|e| FabricError::BadRequest(format!("failed to create R2 directory: {e}")))?;
        let mut loaded = HashMap::new();
        let mut loaded_bytes = 0usize;
        Self::load_dir_recursive(&dir, &dir, &mut loaded, &mut loaded_bytes)?;
        Ok(Self {
            objects: SharedState::new(loaded),
            cf_etags: SharedState::default(),
            root_dir: Some(dir),
            cf_r2: None,
            cf_write_tx: Arc::new(std::sync::Mutex::new(None)),
            selective_cas_min_bytes: None,
        })
    }

    pub fn with_cloudflare(
        root_dir: Option<PathBuf>,
        cf_r2: Arc<CloudflareR2Client>,
    ) -> Result<Self, FabricError> {
        let mut store = match root_dir {
            Some(dir) => Self::open(dir)?,
            None => Self::new(),
        };
        store.cf_r2 = Some(cf_r2);
        // Commission 15 selective bypass: skip duplicate CAS PUTs for small (< 16 KiB) inputs on R2.
        store.selective_cas_min_bytes = Some(16_384);
        Ok(store)
    }

    pub fn has_cloudflare(&self) -> bool {
        self.cf_r2.is_some()
    }

    const MAX_CACHE_ENTRIES: usize = 4096;
    const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;
    const STARTUP_PRELOAD_MAX_BYTES: usize = 32 * 1024 * 1024;
    const MAX_IN_MEMORY_OBJECTS_BYTES: usize = 128 * 1024 * 1024;

    pub(crate) fn has_durable_backing(&self) -> bool {
        self.root_dir.is_some() || self.cf_r2.is_some()
    }

    pub(crate) fn insert_in_cache_map(
        guard: &mut HashMap<String, Vec<u8>>,
        durable: bool,
        key: String,
        data: Vec<u8>,
    ) {
        if !durable {
            let existing = guard.get(&key).map(Vec::len).unwrap_or(0);
            let total: usize = guard.values().map(Vec::len).sum();
            if total.saturating_sub(existing).saturating_add(data.len())
                <= Self::MAX_IN_MEMORY_OBJECTS_BYTES
            {
                guard.insert(key, data);
            }
            return;
        }
        if data.len() > Self::MAX_CACHE_BYTES {
            guard.remove(&key);
            return;
        }
        guard.remove(&key);
        let mut total_bytes: usize = guard.values().map(Vec::len).sum();
        if guard.len() >= Self::MAX_CACHE_ENTRIES
            || total_bytes.saturating_add(data.len()) > Self::MAX_CACHE_BYTES
        {
            let evict_keys: Vec<(String, usize)> =
                guard.iter().map(|(k, v)| (k.clone(), v.len())).collect();
            for (ek, elen) in evict_keys {
                if guard.len() < Self::MAX_CACHE_ENTRIES
                    && total_bytes.saturating_add(data.len()) <= Self::MAX_CACHE_BYTES
                {
                    break;
                }
                if guard.remove(&ek).is_some() {
                    total_bytes = total_bytes.saturating_sub(elen);
                }
            }
        }
        guard.insert(key, data);
    }

    pub(crate) fn insert_cached_object(&self, key: String, data: Vec<u8>) {
        let mut guard = self.objects.write();
        Self::insert_in_cache_map(&mut guard, self.has_durable_backing(), key, data);
    }

    fn load_dir_recursive(
        base: &Path,
        current: &Path,
        out: &mut HashMap<String, Vec<u8>>,
        loaded_bytes: &mut usize,
    ) -> Result<(), FabricError> {
        let entries = fs::read_dir(current)
            .map_err(|e| FabricError::BadRequest(format!("failed to read R2 directory: {e}")))?;
        for entry in entries {
            let entry = entry.map_err(|e| FabricError::BadRequest(e.to_string()))?;
            let path = entry.path();
            if path.is_dir() {
                Self::load_dir_recursive(base, &path, out, loaded_bytes)?;
            } else if path.is_file() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if name.contains(".tmp.") {
                        let _ = fs::remove_file(&path);
                        continue;
                    }
                }
                if *loaded_bytes >= Self::STARTUP_PRELOAD_MAX_BYTES {
                    continue;
                }
                if let Ok(rel) = path.strip_prefix(base) {
                    let key = rel
                        .components()
                        .filter_map(|c| match c {
                            Component::Normal(os) => os.to_str(),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join("/");
                    if !key.is_empty() {
                        if let Ok(bytes) = fs::read(&path) {
                            if loaded_bytes.saturating_add(bytes.len())
                                <= Self::STARTUP_PRELOAD_MAX_BYTES
                            {
                                *loaded_bytes += bytes.len();
                                out.insert(key, bytes);
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn safe_object_path(root: &Path, key: &str) -> Option<PathBuf> {
        let rel = Path::new(key);
        if rel.is_absolute() {
            return None;
        }
        let mut out = root.to_path_buf();
        for comp in rel.components() {
            match comp {
                Component::Normal(part) => out.push(part),
                _ => return None,
            }
        }
        Some(out)
    }

    fn enqueue_cloudflare_put(&self, key: &str, data: &[u8], if_absent: bool) {
        let Some(ref cf) = self.cf_r2 else {
            return;
        };
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let mut guard = match self.cf_write_tx.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if guard.is_none() {
            let (tx, mut rx) = tokio::sync::mpsc::channel::<(String, Vec<u8>, bool)>(2048);
            let cf_client = Arc::clone(cf);
            handle.spawn(async move {
                while let Some((k, body, absent)) = rx.recv().await {
                    let ctype = if k.ends_with(".json") {
                        "application/json"
                    } else {
                        "application/octet-stream"
                    };
                    let _ = cf_client
                        .put_object_conditional(&k, body, ctype, None, absent)
                        .await;
                }
            });
            *guard = Some(tx);
        }
        if let Some(ref tx) = *guard {
            if let Err(err) = tx.try_send((key.to_string(), data.to_vec(), if_absent)) {
                eprintln!("WARN: R2 async write queue saturated for '{key}': {err}");
            }
        }
    }

    pub(crate) fn persist_local_object(&self, key: &str, data: &[u8]) {
        let Some(ref root) = self.root_dir else {
            return;
        };
        let Some(target) = Self::safe_object_path(root, key) else {
            return;
        };
        if let Some(parent) = target.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp_name = format!(
            "{}.tmp.{}",
            target.file_name().and_then(|n| n.to_str()).unwrap_or("obj"),
            Uuid::new_v4().simple()
        );
        let tmp_path = target.with_file_name(tmp_name);
        if fs::write(&tmp_path, data).is_ok() {
            let _ = fs::rename(&tmp_path, &target);
        } else {
            let _ = fs::remove_file(&tmp_path);
        }
    }

    fn persist_object(&self, key: &str, data: &[u8]) {
        self.enqueue_cloudflare_put(key, data, false);
        self.persist_local_object(key, data);
    }

    pub(crate) fn remove_persisted_object(&self, key: &str) {
        self.cf_etags.write().remove(key);
        if let Some(ref cf) = self.cf_r2 {
            let k = key.to_string();
            let _ = run_cf_blocking(cf, move |c| async move { c.delete_object(&k).await });
        }
        let Some(ref root) = self.root_dir else {
            return;
        };
        if let Some(target) = Self::safe_object_path(root, key) {
            let _ = fs::remove_file(target);
        }
    }

    pub fn input_key(tenant_id: &str, run_id: &str) -> String {
        format!("tenants/{tenant_id}/runs/{run_id}/input.json")
    }

    pub fn event_segment_key(tenant_id: &str, run_id: &str, seq: u64) -> String {
        format!("tenants/{tenant_id}/runs/{run_id}/events/{seq:06}.json")
    }

    pub fn result_key(tenant_id: &str, run_id: &str) -> String {
        format!("tenants/{tenant_id}/runs/{run_id}/result.json")
    }

    pub fn manifest_key(tenant_id: &str, run_id: &str) -> String {
        format!("tenants/{tenant_id}/runs/{run_id}/manifest.json")
    }

    pub fn put_bytes(&self, key: &str, data: Vec<u8>) {
        self.insert_cached_object(key.to_string(), data.clone());
        self.persist_object(key, &data);
    }

    fn try_put_checked(&self, key: &str, data: Vec<u8>) -> Result<(), FabricError> {
        if !self.has_durable_backing() {
            let guard = self.objects.read();
            let existing = guard.get(key).map(Vec::len).unwrap_or(0);
            let total: usize = guard.values().map(Vec::len).sum();
            if total.saturating_sub(existing).saturating_add(data.len())
                > Self::MAX_IN_MEMORY_OBJECTS_BYTES
            {
                return Err(FabricError::Conflict(
                    "in-memory object store capacity exceeded".to_string(),
                ));
            }
        }
        self.put_bytes(key, data);
        Ok(())
    }

    pub fn cached_cf_etag(&self, key: &str) -> Option<String> {
        self.cf_etags.read().get(key).cloned()
    }

    pub fn put_bytes_cas(
        &self,
        key: &str,
        data: Vec<u8>,
        expected_etag: Option<&str>,
    ) -> Result<Option<String>, FabricError> {
        self.put_bytes_with_precondition(key, data, expected_etag, expected_etag.is_none())
    }

    fn put_bytes_with_precondition(
        &self,
        key: &str,
        data: Vec<u8>,
        expected_etag: Option<&str>,
        if_absent: bool,
    ) -> Result<Option<String>, FabricError> {
        let mut new_etag = None;
        if let Some(ref cf) = self.cf_r2 {
            let ctype = if key.ends_with(".json") {
                "application/json"
            } else {
                "application/octet-stream"
            };
            new_etag = cf_put_cas_blocking(
                cf,
                key.to_string(),
                data.clone(),
                ctype,
                expected_etag.map(ToString::to_string),
                if_absent,
            )?;
            let mut etags = self.cf_etags.write();
            match &new_etag {
                Some(etag) => {
                    etags.insert(key.to_string(), etag.clone());
                }
                None => {
                    etags.remove(key);
                }
            }
        }
        self.persist_local_object(key, &data);
        self.insert_cached_object(key.to_string(), data);
        Ok(new_etag)
    }

    pub fn acquire_cf_lease(
        &self,
        lock_key: &str,
        owner: &str,
        ttl_ms: u64,
    ) -> Result<bool, FabricError> {
        let Some(ref cf) = self.cf_r2 else {
            return Ok(true);
        };
        cf_acquire_lease_blocking(cf, lock_key.to_string(), owner.to_string(), ttl_ms)
    }

    pub fn release_cf_lease(&self, lock_key: &str, owner: &str) {
        if let Some(ref cf) = self.cf_r2 {
            let _ = cf_release_lease_blocking(cf, lock_key.to_string(), owner.to_string());
        }
    }

    /// Synchronously uploads mutable coordination state to remote Cloudflare R2 (when configured),
    /// refreshes cached ETag metadata, and updates local disk + RAM mirrors.
    pub fn put_bytes_coherent(&self, key: &str, data: Vec<u8>) -> Result<(), FabricError> {
        let _ = self.put_bytes_with_precondition(key, data, None, false)?;
        Ok(())
    }

    /// Conditional write: only stores if the key does not already exist (immutable event segments).
    pub fn put_if_absent(&self, key: &str, data: Vec<u8>) -> bool {
        {
            let mut guard = self.objects.write();
            if guard.contains_key(key) {
                return false;
            }
            if let Some(ref root) = self.root_dir {
                if let Some(target) = Self::safe_object_path(root, key) {
                    if !write_new_file_exclusive(&target, &data) {
                        return false;
                    }
                }
            }
            Self::insert_in_cache_map(
                &mut guard,
                self.has_durable_backing(),
                key.to_string(),
                data.clone(),
            );
        }
        self.enqueue_cloudflare_put(key, &data, true);
        true
    }

    pub fn get_bytes(&self, key: &str) -> Result<Vec<u8>, FabricError> {
        if let Some(bytes) = self.objects.read().get(key).cloned() {
            return Ok(bytes);
        }
        if let Some(ref root) = self.root_dir {
            if let Some(path) = Self::safe_object_path(root, key) {
                if let Ok(bytes) = fs::read(&path) {
                    self.insert_cached_object(key.to_string(), bytes.clone());
                    return Ok(bytes);
                }
            }
        }
        if let Some(ref cf) = self.cf_r2 {
            if let Some((etag, Some(bytes))) =
                cf_head_and_fetch_if_stale(cf, key.to_string(), None)?
            {
                self.cf_etags.write().insert(key.to_string(), etag);
                self.persist_local_object(key, &bytes);
                self.insert_cached_object(key.to_string(), bytes.clone());
                return Ok(bytes);
            }
        }
        Err(FabricError::ArtifactNotFound(key.to_string()))
    }

    /// Returns the sorted, deduplicated list of known object keys beginning with `prefix`
    /// across in-memory cache and on-disk `root_dir`.
    pub fn list_keys_with_prefix(&self, prefix: &str) -> Vec<String> {
        let mut keys = std::collections::BTreeSet::new();
        for k in self.objects.read().keys() {
            if k.starts_with(prefix) && !k.contains(".tmp.") {
                keys.insert(k.clone());
            }
        }
        if let Some(ref root) = self.root_dir {
            collect_keys_under_prefix(root, root, prefix, &mut keys);
        }
        keys.into_iter().collect()
    }

    /// Removes an object from memory and persistent storage (if enabled).
    pub fn delete_bytes(&self, key: &str) -> bool {
        let removed = self.objects.write().remove(key).is_some();
        self.remove_persisted_object(key);
        removed
    }

    /// Returns `(modified_nanos_since_unix_epoch, file_len)` when disk persistence is enabled.
    /// Allows multi-replica readers sharing a volume to detect remote writes with a single `stat`.
    pub fn disk_version_token(&self, key: &str) -> Option<(u128, u64)> {
        let root = self.root_dir.as_ref()?;
        let path = Self::safe_object_path(root, key)?;
        let meta = fs::metadata(path).ok()?;
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Some((modified, meta.len()))
    }

    /// Reads the latest committed bytes directly from remote Cloudflare R2 (via ETag coherence
    /// check) or shared disk when configured, bypassing stale process-local RAM cache.
    pub fn get_bytes_fresh(&self, key: &str) -> Result<Vec<u8>, FabricError> {
        if let Some(ref cf) = self.cf_r2 {
            let known_etag = self
                .cf_etags
                .read()
                .get(key)
                .filter(|_| self.objects.read().contains_key(key))
                .cloned();
            match cf_head_and_fetch_if_stale(cf, key.to_string(), known_etag)? {
                None => {
                    self.cf_etags.write().remove(key);
                    self.objects.write().remove(key);
                    if let Some(ref root) = self.root_dir {
                        if let Some(path) = Self::safe_object_path(root, key) {
                            let _ = fs::remove_file(path);
                        }
                    }
                    return Err(FabricError::ArtifactNotFound(key.to_string()));
                }
                Some((etag, None)) => {
                    if let Some(cached) = self.objects.read().get(key).cloned() {
                        return Ok(cached);
                    }
                    // Rare race between etag check and eviction: refetch without known_etag
                    if let Some((_, Some(bytes))) =
                        cf_head_and_fetch_if_stale(cf, key.to_string(), None)?
                    {
                        self.cf_etags.write().insert(key.to_string(), etag);
                        self.persist_local_object(key, &bytes);
                        self.insert_cached_object(key.to_string(), bytes.clone());
                        return Ok(bytes);
                    }
                    return Err(FabricError::ArtifactNotFound(key.to_string()));
                }
                Some((etag, Some(bytes))) => {
                    self.cf_etags.write().insert(key.to_string(), etag);
                    self.persist_local_object(key, &bytes);
                    self.insert_cached_object(key.to_string(), bytes.clone());
                    return Ok(bytes);
                }
            }
        }
        if let Some(ref root) = self.root_dir {
            if let Some(path) = Self::safe_object_path(root, key) {
                match fs::read(&path) {
                    Ok(bytes) => {
                        self.insert_cached_object(key.to_string(), bytes.clone());
                        return Ok(bytes);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        self.objects.write().remove(key);
                        return Err(FabricError::ArtifactNotFound(key.to_string()));
                    }
                    Err(_) => {}
                }
            }
        }
        self.get_bytes(key)
    }

    /// Acquires a cross-process advisory lock file under `root_dir` (when configured) and returns an
    /// RAII guard that removes the lockfile on drop. Returns `Ok(None)` when running purely in-memory.
    pub fn acquire_file_lock(&self, lock_key: &str) -> Result<Option<DiskFileLock>, FabricError> {
        let Some(ref root) = self.root_dir else {
            return Ok(None);
        };
        let Some(lock_path) = Self::safe_object_path(root, lock_key) else {
            return Ok(None);
        };
        acquire_lock_at(lock_path, lock_key).map(Some)
    }

    /// Acquires a cross-process advisory lock file under `root_dir` (when configured) with
    /// bounded wait and stale-lock recovery so concurrent replicas sharing a disk volume serialize mutations.
    pub fn try_with_file_lock<F, T>(&self, lock_key: &str, f: F) -> Result<T, FabricError>
    where
        F: FnOnce() -> Result<T, FabricError>,
    {
        let _guard = self.acquire_file_lock(lock_key)?;
        f()
    }

    /// Async read-through: checks memory, then local disk, then remote Cloudflare R2.
    pub async fn get_bytes_async(&self, key: &str) -> Result<Vec<u8>, FabricError> {
        if let Some(bytes) = self.objects.read().get(key).cloned() {
            return Ok(bytes);
        }
        if let Some(ref root) = self.root_dir {
            if let Some(path) = Self::safe_object_path(root, key) {
                if let Ok(bytes) = fs::read(&path) {
                    self.insert_cached_object(key.to_string(), bytes.clone());
                    return Ok(bytes);
                }
            }
        }
        if let Some(ref cf) = self.cf_r2 {
            if let Some(bytes) = cf.get_object(key).await? {
                self.persist_local_object(key, &bytes);
                self.insert_cached_object(key.to_string(), bytes.clone());
                return Ok(bytes);
            }
        }
        Err(FabricError::ArtifactNotFound(key.to_string()))
    }

    pub fn store_input(
        &self,
        tenant_id: &str,
        run_id: &str,
        messages: &[ChatMessage],
    ) -> Result<(String, String), FabricError> {
        let key = Self::input_key(tenant_id, run_id);
        let bytes = serde_json::to_vec_pretty(messages)
            .map_err(|e| FabricError::BadRequest(e.to_string()))?;
        let checksum = sha256_hex(&bytes);
        self.try_put_checked(&key, bytes.clone())?;
        let should_write_cas = self
            .selective_cas_min_bytes
            .map(|min| bytes.len() >= min)
            .unwrap_or(true);
        if should_write_cas {
            let cas_key = Self::cas_key(tenant_id, &checksum);
            self.put_if_absent(&cas_key, bytes);
        }
        Ok((key, checksum))
    }

    pub fn load_input(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<Vec<ChatMessage>, FabricError> {
        let key = Self::input_key(tenant_id, run_id);
        let bytes = self.get_bytes(&key)?;
        serde_json::from_slice(&bytes).map_err(|e| FabricError::BadRequest(e.to_string()))
    }

    pub async fn load_input_async(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<Vec<ChatMessage>, FabricError> {
        let key = Self::input_key(tenant_id, run_id);
        let bytes = self.get_bytes_async(&key).await?;
        serde_json::from_slice(&bytes).map_err(|e| FabricError::BadRequest(e.to_string()))
    }

    pub fn store_event_segment(
        &self,
        tenant_id: &str,
        run_id: &str,
        event: &RunEvent,
    ) -> Result<String, FabricError> {
        let key = Self::event_segment_key(tenant_id, run_id, event.id);
        let bytes =
            serde_json::to_vec_pretty(event).map_err(|e| FabricError::BadRequest(e.to_string()))?;
        self.put_if_absent(&key, bytes);
        Ok(key)
    }

    pub fn list_event_segments(
        &self,
        tenant_id: &str,
        run_id: &str,
        after_id: Option<u64>,
    ) -> Result<Vec<RunEvent>, FabricError> {
        let prefix = format!("tenants/{tenant_id}/runs/{run_id}/events/");
        let mut by_id = std::collections::BTreeMap::new();
        {
            let guard = self.objects.read();
            for (k, bytes) in guard.iter() {
                if k.starts_with(&prefix) && !k.contains(".tmp.") && k.ends_with(".json") {
                    let ev: RunEvent = serde_json::from_slice(bytes)
                        .map_err(|e| FabricError::BadRequest(e.to_string()))?;
                    if after_id.is_none_or(|cursor| ev.id > cursor) {
                        by_id.insert(ev.id, ev);
                    }
                }
            }
        }
        if let Some(ref root) = self.root_dir {
            if let Some(events_dir) = Self::safe_object_path(root, &prefix) {
                if let Ok(entries) = fs::read_dir(events_dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                                if name.contains(".tmp.") || !name.ends_with(".json") {
                                    continue;
                                }
                                if let Ok(bytes) = fs::read(&path) {
                                    let ev: RunEvent = serde_json::from_slice(&bytes)
                                        .map_err(|e| FabricError::BadRequest(e.to_string()))?;
                                    if after_id.is_none_or(|cursor| ev.id > cursor) {
                                        by_id.entry(ev.id).or_insert(ev);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(by_id.into_values().collect())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn store_result_and_manifest(
        &self,
        tenant_id: &str,
        run_id: &str,
        provider: ProviderKind,
        model: &str,
        result: &NormalizedResult,
        event_segment_keys: Vec<String>,
        usage: UsageRecord,
        terminal_status: RunStatus,
    ) -> Result<ResultManifest, FabricError> {
        let input_key = Self::input_key(tenant_id, run_id);
        let input_bytes = self.get_bytes(&input_key)?;
        let input_checksum_sha256 = sha256_hex(&input_bytes);

        let result_key = Self::result_key(tenant_id, run_id);
        let result_bytes = serde_json::to_vec_pretty(result)
            .map_err(|e| FabricError::BadRequest(e.to_string()))?;
        let result_checksum_sha256 = sha256_hex(&result_bytes);
        self.try_put_checked(&result_key, result_bytes.clone())?;
        let cas_result_key = Self::cas_key(tenant_id, &result_checksum_sha256);
        self.put_if_absent(&cas_result_key, result_bytes);

        let manifest = ResultManifest {
            run_id: run_id.to_string(),
            tenant_id: tenant_id.to_string(),
            application_id: result.application_id.clone(),
            tenant_application_id: result.tenant_application_id.clone(),
            provider,
            model: model.to_string(),
            input_key,
            input_checksum_sha256,
            event_segment_keys,
            result_key,
            result_checksum_sha256,
            usage,
            terminal_status,
            created_at: Utc::now(),
        };

        let manifest_key = Self::manifest_key(tenant_id, run_id);
        let manifest_bytes = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| FabricError::BadRequest(e.to_string()))?;
        self.try_put_checked(&manifest_key, manifest_bytes)?;

        Ok(manifest)
    }

    fn decode_verified_tenant<T: serde::de::DeserializeOwned>(
        bytes: &[u8],
        tenant_id: &str,
        get_tid: impl FnOnce(&T) -> &str,
    ) -> Result<T, FabricError> {
        let item: T =
            serde_json::from_slice(bytes).map_err(|e| FabricError::BadRequest(e.to_string()))?;
        let actual = get_tid(&item);
        if actual != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: actual.to_string(),
            });
        }
        Ok(item)
    }

    pub fn load_result(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<NormalizedResult, FabricError> {
        let bytes = self.get_bytes(&Self::result_key(tenant_id, run_id))?;
        Self::decode_verified_tenant(&bytes, tenant_id, |r: &NormalizedResult| &r.tenant_id)
    }

    pub fn load_manifest(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ResultManifest, FabricError> {
        let bytes = self.get_bytes(&Self::manifest_key(tenant_id, run_id))?;
        Self::decode_verified_tenant(&bytes, tenant_id, |m: &ResultManifest| &m.tenant_id)
    }

    pub async fn load_result_async(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<NormalizedResult, FabricError> {
        let bytes = self
            .get_bytes_async(&Self::result_key(tenant_id, run_id))
            .await?;
        Self::decode_verified_tenant(&bytes, tenant_id, |r: &NormalizedResult| &r.tenant_id)
    }

    pub async fn load_manifest_async(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ResultManifest, FabricError> {
        let bytes = self
            .get_bytes_async(&Self::manifest_key(tenant_id, run_id))
            .await?;
        Self::decode_verified_tenant(&bytes, tenant_id, |m: &ResultManifest| &m.tenant_id)
    }
}
