// [LAYER: INFRASTRUCTURE]
use chrono::Utc;
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use uuid::Uuid;

use crate::crypto::sha256_hex;
use crate::domain::interfaces::IR2ObjectStore;
use crate::domain::types::{
    ChatMessage, FabricError, NormalizedResult, ProviderKind, ResultManifest, RunEvent, RunStatus,
    UsageRecord,
};
use crate::infrastructure::r2_coherence::{
    acquire_lock_at, cf_acquire_lease_blocking, cf_head_and_fetch_if_stale, cf_put_cas_blocking,
    cf_release_lease_blocking, run_cf_blocking,
};
use crate::infrastructure::CloudflareR2Client;
pub use crate::infrastructure::DiskFileLock;
use crate::plumbing::sync::SharedState;

/// R2 Object Store abstraction representing Cloudflare R2 with strong read-after-write
/// consistency and conditional write semantics (`put_if_absent`).
/// When opened with a `root_dir`, all writes and deletes are atomically persisted to disk.
#[derive(Clone, Default)]
pub struct R2ObjectStore {
    objects: SharedState<HashMap<String, Vec<u8>>>,
    cf_etags: SharedState<HashMap<String, String>>,
    root_dir: Option<PathBuf>,
    cf_r2: Option<Arc<CloudflareR2Client>>,
    cf_write_tx:
        Arc<std::sync::Mutex<Option<tokio::sync::mpsc::UnboundedSender<(String, Vec<u8>)>>>>,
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
        Self::load_dir_recursive(&dir, &dir, &mut loaded)?;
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

    fn load_dir_recursive(
        base: &Path,
        current: &Path,
        out: &mut HashMap<String, Vec<u8>>,
    ) -> Result<(), FabricError> {
        let entries = fs::read_dir(current)
            .map_err(|e| FabricError::BadRequest(format!("failed to read R2 directory: {e}")))?;
        for entry in entries {
            let entry = entry.map_err(|e| FabricError::BadRequest(e.to_string()))?;
            let path = entry.path();
            if path.is_dir() {
                Self::load_dir_recursive(base, &path, out)?;
            } else if path.is_file() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if name.contains(".tmp.") {
                        let _ = fs::remove_file(&path);
                        continue;
                    }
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
                            out.insert(key, bytes);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn safe_object_path(root: &Path, key: &str) -> Option<PathBuf> {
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

    fn enqueue_cloudflare_put(&self, key: &str, data: &[u8]) {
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
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(String, Vec<u8>)>();
            let cf_client = Arc::clone(cf);
            handle.spawn(async move {
                while let Some((k, body)) = rx.recv().await {
                    let ctype = if k.ends_with(".json") {
                        "application/json"
                    } else {
                        "application/octet-stream"
                    };
                    let _ = cf_client.put_object(&k, body, ctype).await;
                }
            });
            *guard = Some(tx);
        }
        if let Some(ref tx) = *guard {
            let _ = tx.send((key.to_string(), data.to_vec()));
        }
    }

    fn persist_local_object(&self, key: &str, data: &[u8]) {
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
        self.enqueue_cloudflare_put(key, data);
        self.persist_local_object(key, data);
    }

    fn remove_persisted_object(&self, key: &str) {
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

    pub fn cas_key(tenant_id: &str, hash_hex: &str) -> String {
        format!("tenants/{tenant_id}/cas/{}", hash_hex.to_ascii_lowercase())
    }

    /// Check if a hash string is a valid 64-character lowercase/uppercase hex SHA-256 digest.
    pub fn is_valid_sha256_hex(h: &str) -> bool {
        crate::crypto::is_valid_sha256_hex(h)
    }

    /// Stores a blob under its cryptographic SHA-256 digest in the tenant CAS namespace.
    /// Provides atomic publication and deduplication via put_if_absent.
    pub fn put_cas_blob(&self, tenant_id: &str, data: Vec<u8>) -> (String, String) {
        let hash = sha256_hex(&data);
        let key = Self::cas_key(tenant_id, &hash);
        self.put_if_absent(&key, data);
        (key, hash)
    }

    /// Retrieves a blob by its content hash and verifies cryptographic integrity on read.
    pub fn get_cas_blob(
        &self,
        tenant_id: &str,
        expected_hash: &str,
    ) -> Result<Vec<u8>, FabricError> {
        if !Self::is_valid_sha256_hex(expected_hash) {
            return Err(FabricError::BadRequest(format!(
                "invalid CAS SHA-256 hash format: {expected_hash}"
            )));
        }
        let expected_hash_lower = expected_hash.to_ascii_lowercase();
        let key = Self::cas_key(tenant_id, &expected_hash_lower);
        let bytes = self.get_bytes(&key)?;
        let actual_hash = sha256_hex(&bytes);
        if actual_hash != expected_hash_lower {
            return Err(FabricError::BadRequest(format!(
                "CAS integrity verification failed: expected {expected_hash_lower}, got {actual_hash}"
            )));
        }
        Ok(bytes)
    }

    /// Check if a CAS blob exists for the tenant without loading the entire payload into memory.
    pub fn cas_blob_exists(&self, tenant_id: &str, hash_hex: &str) -> bool {
        if !Self::is_valid_sha256_hex(hash_hex) {
            return false;
        }
        let key = Self::cas_key(tenant_id, hash_hex);
        self.objects.read().contains_key(&key)
    }

    /// Checks if a CAS blob is actively referenced by any run manifest belonging to the tenant.
    pub fn is_cas_blob_referenced(&self, tenant_id: &str, hash_hex: &str) -> bool {
        let hash_lower = hash_hex.to_ascii_lowercase();
        let prefix = format!("tenants/{tenant_id}/runs/");
        let guard = self.objects.read();
        for (k, v) in guard.iter() {
            if k.starts_with(&prefix) && k.ends_with("/manifest.json") {
                if let Ok(manifest) = serde_json::from_slice::<ResultManifest>(v) {
                    if manifest
                        .input_checksum_sha256
                        .eq_ignore_ascii_case(&hash_lower)
                        || manifest
                            .result_checksum_sha256
                            .eq_ignore_ascii_case(&hash_lower)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Safely delete a CAS blob from the tenant namespace.
    /// Rejects deletion with BadRequest if the blob is actively referenced by a run manifest.
    pub fn delete_cas_blob(&self, tenant_id: &str, hash_hex: &str) -> Result<bool, FabricError> {
        if !Self::is_valid_sha256_hex(hash_hex) {
            return Err(FabricError::BadRequest(format!(
                "invalid CAS SHA-256 hash format: {hash_hex}"
            )));
        }
        if self.is_cas_blob_referenced(tenant_id, hash_hex) {
            return Err(FabricError::BadRequest(format!(
                "cannot delete CAS blob '{hash_hex}': actively referenced by tenant run manifest"
            )));
        }
        let key = Self::cas_key(tenant_id, hash_hex);
        let mut guard = self.objects.write();
        let removed = guard.remove(&key).is_some();
        if removed {
            self.remove_persisted_object(&key);
        }
        Ok(removed)
    }

    /// Garbage collection: scans and deletes unreferenced CAS blobs for the given tenant.
    /// Referenced blobs are safely retained.
    pub fn garbage_collect_cas_blobs(&self, tenant_id: &str) -> Result<Vec<String>, FabricError> {
        let prefix = format!("tenants/{tenant_id}/cas/");
        let candidate_hashes: Vec<String> = {
            let guard = self.objects.read();
            guard
                .keys()
                .filter(|k| k.starts_with(&prefix))
                .filter_map(|k| k.strip_prefix(&prefix).map(|s| s.to_string()))
                .collect()
        };

        let mut deleted = Vec::new();
        for hash in candidate_hashes {
            if !self.is_cas_blob_referenced(tenant_id, &hash) {
                let key = Self::cas_key(tenant_id, &hash);
                let mut guard = self.objects.write();
                if guard.remove(&key).is_some() {
                    self.remove_persisted_object(&key);
                    deleted.push(hash);
                }
            }
        }
        Ok(deleted)
    }

    pub fn put_bytes(&self, key: &str, data: Vec<u8>) {
        let mut guard = self.objects.write();
        self.persist_object(key, &data);
        guard.insert(key.to_string(), data);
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
        self.objects.write().insert(key.to_string(), data);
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
        let mut guard = self.objects.write();
        if guard.contains_key(key) {
            false
        } else {
            self.persist_object(key, &data);
            guard.insert(key.to_string(), data);
            true
        }
    }

    pub fn get_bytes(&self, key: &str) -> Result<Vec<u8>, FabricError> {
        if let Some(bytes) = self.objects.read().get(key).cloned() {
            return Ok(bytes);
        }
        if let Some(ref root) = self.root_dir {
            if let Some(path) = Self::safe_object_path(root, key) {
                if let Ok(bytes) = fs::read(&path) {
                    self.objects.write().insert(key.to_string(), bytes.clone());
                    return Ok(bytes);
                }
            }
        }
        Err(FabricError::ArtifactNotFound(key.to_string()))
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
                        self.objects.write().insert(key.to_string(), bytes.clone());
                        return Ok(bytes);
                    }
                    return Err(FabricError::ArtifactNotFound(key.to_string()));
                }
                Some((etag, Some(bytes))) => {
                    self.cf_etags.write().insert(key.to_string(), etag);
                    self.persist_local_object(key, &bytes);
                    self.objects.write().insert(key.to_string(), bytes.clone());
                    return Ok(bytes);
                }
            }
        }
        if let Some(ref root) = self.root_dir {
            if let Some(path) = Self::safe_object_path(root, key) {
                match fs::read(&path) {
                    Ok(bytes) => {
                        self.objects.write().insert(key.to_string(), bytes.clone());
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
        if let Ok(bytes) = self.get_bytes(key) {
            return Ok(bytes);
        }
        if let Some(ref cf) = self.cf_r2 {
            if let Some(bytes) = cf.get_object(key).await? {
                self.objects.write().insert(key.to_string(), bytes.clone());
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
        self.put_bytes(&key, bytes.clone());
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
        if let Some(ref root) = self.root_dir {
            if let Some(events_dir) = Self::safe_object_path(root, &prefix) {
                if let Ok(entries) = fs::read_dir(events_dir) {
                    let mut write_guard = self.objects.write();
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                                let key = format!("{prefix}{name}");
                                if !write_guard.contains_key(&key) {
                                    if let Ok(bytes) = fs::read(&path) {
                                        write_guard.insert(key, bytes);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let guard = self.objects.read();
        let mut keys: Vec<String> = guard
            .keys()
            .filter(|k| k.starts_with(&prefix))
            .cloned()
            .collect();
        keys.sort();

        let mut events = Vec::new();
        for k in keys {
            if let Some(bytes) = guard.get(&k) {
                let ev: RunEvent = serde_json::from_slice(bytes)
                    .map_err(|e| FabricError::BadRequest(e.to_string()))?;
                if let Some(cursor) = after_id {
                    if ev.id <= cursor {
                        continue;
                    }
                }
                events.push(ev);
            }
        }
        Ok(events)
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
        self.put_bytes(&result_key, result_bytes.clone());
        let cas_result_key = Self::cas_key(tenant_id, &result_checksum_sha256);
        self.put_if_absent(&cas_result_key, result_bytes);

        let manifest = ResultManifest {
            run_id: run_id.to_string(),
            tenant_id: tenant_id.to_string(),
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
        self.put_bytes(&manifest_key, manifest_bytes);

        Ok(manifest)
    }

    pub fn load_result(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<NormalizedResult, FabricError> {
        let key = Self::result_key(tenant_id, run_id);
        let bytes = self.get_bytes(&key)?;
        let res: NormalizedResult =
            serde_json::from_slice(&bytes).map_err(|e| FabricError::BadRequest(e.to_string()))?;
        if res.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: res.tenant_id,
            });
        }
        Ok(res)
    }

    pub fn load_manifest(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ResultManifest, FabricError> {
        let key = Self::manifest_key(tenant_id, run_id);
        let bytes = self.get_bytes(&key)?;
        let manifest: ResultManifest =
            serde_json::from_slice(&bytes).map_err(|e| FabricError::BadRequest(e.to_string()))?;
        if manifest.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: manifest.tenant_id,
            });
        }
        Ok(manifest)
    }

    pub async fn load_result_async(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<NormalizedResult, FabricError> {
        let key = Self::result_key(tenant_id, run_id);
        let bytes = self.get_bytes_async(&key).await?;
        let res: NormalizedResult =
            serde_json::from_slice(&bytes).map_err(|e| FabricError::BadRequest(e.to_string()))?;
        if res.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: res.tenant_id,
            });
        }
        Ok(res)
    }

    pub async fn load_manifest_async(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ResultManifest, FabricError> {
        let key = Self::manifest_key(tenant_id, run_id);
        let bytes = self.get_bytes_async(&key).await?;
        let manifest: ResultManifest =
            serde_json::from_slice(&bytes).map_err(|e| FabricError::BadRequest(e.to_string()))?;
        if manifest.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: manifest.tenant_id,
            });
        }
        Ok(manifest)
    }
}

impl IR2ObjectStore for R2ObjectStore {
    fn put_bytes(&self, key: &str, data: Vec<u8>) {
        R2ObjectStore::put_bytes(self, key, data);
    }

    fn put_if_absent(&self, key: &str, data: Vec<u8>) -> bool {
        R2ObjectStore::put_if_absent(self, key, data)
    }

    fn get_bytes(&self, key: &str) -> Result<Vec<u8>, FabricError> {
        R2ObjectStore::get_bytes(self, key)
    }

    fn load_manifest(&self, tenant_id: &str, run_id: &str) -> Result<ResultManifest, FabricError> {
        R2ObjectStore::load_manifest(self, tenant_id, run_id)
    }

    fn put_cas_blob(&self, tenant_id: &str, data: Vec<u8>) -> (String, String) {
        R2ObjectStore::put_cas_blob(self, tenant_id, data)
    }

    fn get_cas_blob(&self, tenant_id: &str, expected_hash: &str) -> Result<Vec<u8>, FabricError> {
        R2ObjectStore::get_cas_blob(self, tenant_id, expected_hash)
    }

    fn cas_blob_exists(&self, tenant_id: &str, hash_hex: &str) -> bool {
        R2ObjectStore::cas_blob_exists(self, tenant_id, hash_hex)
    }

    fn is_cas_blob_referenced(&self, tenant_id: &str, hash_hex: &str) -> bool {
        R2ObjectStore::is_cas_blob_referenced(self, tenant_id, hash_hex)
    }

    fn delete_cas_blob(&self, tenant_id: &str, hash_hex: &str) -> Result<bool, FabricError> {
        R2ObjectStore::delete_cas_blob(self, tenant_id, hash_hex)
    }

    fn garbage_collect_cas_blobs(&self, tenant_id: &str) -> Result<Vec<String>, FabricError> {
        R2ObjectStore::garbage_collect_cas_blobs(self, tenant_id)
    }
}
