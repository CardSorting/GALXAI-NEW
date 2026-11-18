// [LAYER: INFRASTRUCTURE]
//! Content-Addressable Storage (CAS) operations and O(N) garbage collection on `R2ObjectStore`.

use std::collections::HashSet;

use crate::domain::interfaces::IR2ObjectStore;
use crate::domain::types::{FabricError, ResultManifest};
use crate::infrastructure::r2_coherence::run_cf_blocking;
use crate::plumbing::crypto::sha256_hex;
use crate::storage::R2ObjectStore;

impl R2ObjectStore {
    pub fn cas_key(tenant_id: &str, hash_hex: &str) -> String {
        format!("tenants/{tenant_id}/cas/{}", hash_hex.to_ascii_lowercase())
    }

    /// Check if a hash string is a valid 64-character hex SHA-256 digest.
    pub fn is_valid_sha256_hex(h: &str) -> bool {
        crate::plumbing::crypto::is_valid_sha256_hex(h)
    }

    /// Stores a blob under its cryptographic SHA-256 digest in the tenant CAS namespace.
    /// Provides atomic publication and deduplication via `put_if_absent`.
    pub fn put_cas_blob(&self, tenant_id: &str, data: Vec<u8>) -> (String, String) {
        let hash = sha256_hex(&data);
        let key = Self::cas_key(tenant_id, &hash);
        self.put_if_absent(&key, data);
        (key, hash)
    }

    /// Retrieves a blob by its content hash (with R2 read-through fallback) and verifies
    /// cryptographic integrity on read.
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
        let bytes = match self.get_bytes(&key) {
            Ok(b) => b,
            Err(FabricError::ArtifactNotFound(_)) if self.cf_r2.is_some() => {
                let Some(ref cf) = self.cf_r2 else {
                    return Err(FabricError::ArtifactNotFound(key));
                };
                let k = key.clone();
                match run_cf_blocking(cf, move |c| async move { c.get_object(&k).await })? {
                    Some(b) => {
                        self.persist_local_object(&key, &b);
                        self.insert_cached_object(key.clone(), b.clone());
                        b
                    }
                    None => return Err(FabricError::ArtifactNotFound(key)),
                }
            }
            Err(e) => return Err(e),
        };
        let actual_hash = sha256_hex(&bytes);
        if actual_hash != expected_hash_lower {
            return Err(FabricError::BadRequest(format!(
                "CAS integrity verification failed: expected {expected_hash_lower}, got {actual_hash}"
            )));
        }
        Ok(bytes)
    }

    /// Check if a CAS blob exists in RAM, shared disk, or remote Cloudflare R2 without returning bytes.
    pub fn cas_blob_exists(&self, tenant_id: &str, hash_hex: &str) -> bool {
        if !Self::is_valid_sha256_hex(hash_hex) {
            return false;
        }
        let key = Self::cas_key(tenant_id, hash_hex);
        if self.objects.read().contains_key(&key) {
            return true;
        }
        if let Some(ref root) = self.root_dir {
            if let Some(path) = Self::safe_object_path(root, &key) {
                if path.is_file() {
                    return true;
                }
            }
        }
        if let Some(ref cf) = self.cf_r2 {
            let k = key.clone();
            if let Ok(exists) = run_cf_blocking(cf, move |c| async move { c.head_object(&k).await })
            {
                return exists;
            }
        }
        false
    }

    /// Collects all lowercase CAS hashes referenced by any tenant run manifest, input, result,
    /// or published CMS bundle in RAM or on disk so in-flight runs and live sites cannot have their blobs evicted.
    fn collect_referenced_cas_hashes(
        objects: &std::collections::HashMap<String, Vec<u8>>,
        tenant_id: &str,
        root_dir: Option<&std::path::Path>,
    ) -> HashSet<String> {
        #[derive(serde::Deserialize)]
        struct CmsAppPublishedRef {
            #[serde(default)]
            published: Option<CmsPublishedHash>,
        }
        #[derive(serde::Deserialize)]
        struct CmsPublishedHash {
            bundle_cas_hash: String,
        }

        let runs_prefix = format!("tenants/{tenant_id}/runs/");
        let cms_apps_prefix = format!("tenants/{tenant_id}/cms/apps/");
        let mut referenced = HashSet::new();
        for (k, v) in objects.iter() {
            if k.starts_with(&runs_prefix) {
                if k.ends_with("/manifest.json") {
                    if let Ok(manifest) = serde_json::from_slice::<ResultManifest>(v) {
                        referenced.insert(manifest.input_checksum_sha256.to_ascii_lowercase());
                        referenced.insert(manifest.result_checksum_sha256.to_ascii_lowercase());
                    }
                } else if k.ends_with("/input.json") || k.ends_with("/result.json") {
                    referenced.insert(sha256_hex(v));
                }
            } else if k.starts_with(&cms_apps_prefix) && k.ends_with(".json") {
                if let Ok(app) = serde_json::from_slice::<CmsAppPublishedRef>(v) {
                    if let Some(pub_rec) = app.published {
                        let hash = pub_rec.bundle_cas_hash.trim().to_ascii_lowercase();
                        if !hash.is_empty() {
                            referenced.insert(hash);
                        }
                    }
                }
            }
        }
        if let Some(root) = root_dir {
            if let Some(runs_dir) = Self::safe_object_path(root, &runs_prefix) {
                if let Ok(entries) = std::fs::read_dir(runs_dir) {
                    for entry in entries.flatten() {
                        let run_dir = entry.path();
                        let mpath = run_dir.join("manifest.json");
                        if let Ok(bytes) = std::fs::read(&mpath) {
                            if let Ok(manifest) = serde_json::from_slice::<ResultManifest>(&bytes) {
                                referenced
                                    .insert(manifest.input_checksum_sha256.to_ascii_lowercase());
                                referenced
                                    .insert(manifest.result_checksum_sha256.to_ascii_lowercase());
                            }
                        }
                        for leaf in ["input.json", "result.json"] {
                            if let Ok(bytes) = std::fs::read(run_dir.join(leaf)) {
                                referenced.insert(sha256_hex(&bytes));
                            }
                        }
                    }
                }
            }
            if let Some(cms_dir) = Self::safe_object_path(root, &cms_apps_prefix) {
                if let Ok(entries) = std::fs::read_dir(cms_dir) {
                    for entry in entries.flatten() {
                        let app_path = entry.path();
                        if app_path.extension().and_then(|e| e.to_str()) == Some("json") {
                            if let Ok(bytes) = std::fs::read(&app_path) {
                                if let Ok(app) =
                                    serde_json::from_slice::<CmsAppPublishedRef>(&bytes)
                                {
                                    if let Some(pub_rec) = app.published {
                                        let hash =
                                            pub_rec.bundle_cas_hash.trim().to_ascii_lowercase();
                                        if !hash.is_empty() {
                                            referenced.insert(hash);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        referenced
    }

    /// Computes total stored bytes under `tenants/{tenant_id}/` across memory and local disk.
    pub fn tenant_storage_bytes(&self, tenant_id: &str) -> u64 {
        let prefix = format!("tenants/{tenant_id}/");
        let mut seen_keys = HashSet::new();
        let mut total = 0u64;
        {
            let guard = self.objects.read();
            for (k, v) in guard.iter() {
                if k.starts_with(&prefix) && !k.contains(".tmp.") {
                    seen_keys.insert(k.clone());
                    total = total.saturating_add(v.len() as u64);
                }
            }
        }
        if let Some(root) = self.root_dir.as_deref() {
            for key in self.list_keys_with_prefix(&prefix) {
                if !seen_keys.contains(&key) {
                    if let Some((_, len)) = self.disk_version_token(&key) {
                        total = total.saturating_add(len);
                    }
                }
            }
            let _ = root;
        }
        total
    }

    /// Checks if a CAS blob is actively referenced by any run manifest belonging to the tenant.
    pub fn is_cas_blob_referenced(&self, tenant_id: &str, hash_hex: &str) -> bool {
        let hash_lower = hash_hex.to_ascii_lowercase();
        let guard = self.objects.read();
        Self::collect_referenced_cas_hashes(&guard, tenant_id, self.root_dir.as_deref())
            .contains(&hash_lower)
    }

    /// Safely delete a CAS blob from the tenant namespace.
    /// Rejects deletion with `BadRequest` if the blob is actively referenced by a run manifest.
    pub fn delete_cas_blob(&self, tenant_id: &str, hash_hex: &str) -> Result<bool, FabricError> {
        if !Self::is_valid_sha256_hex(hash_hex) {
            return Err(FabricError::BadRequest(format!(
                "invalid CAS SHA-256 hash format: {hash_hex}"
            )));
        }
        let hash_lower = hash_hex.to_ascii_lowercase();
        let key = Self::cas_key(tenant_id, &hash_lower);
        let _file_lock = self.acquire_file_lock(&format!(".locks/cas_{tenant_id}_{hash_lower}"))?;
        let (existed_in_ram, existed_on_disk) = {
            let mut guard = self.objects.write();
            if Self::collect_referenced_cas_hashes(&guard, tenant_id, self.root_dir.as_deref())
                .contains(&hash_lower)
            {
                return Err(FabricError::BadRequest(format!(
                    "cannot delete CAS blob '{hash_hex}': actively referenced by tenant run manifest"
                )));
            }
            let in_ram = guard.remove(&key).is_some();
            let on_disk = self
                .root_dir
                .as_deref()
                .and_then(|root| Self::safe_object_path(root, &key))
                .is_some_and(|p| p.is_file());
            if in_ram || on_disk {
                self.remove_persisted_object(&key);
            }
            (in_ram, on_disk)
        };
        Ok(existed_in_ram || existed_on_disk)
    }

    /// Single-pass O(N) garbage collection: collects all referenced hashes across tenant manifests,
    /// removes unreferenced CAS blobs atomically in memory, and then purges persisted copies on disk.
    pub fn garbage_collect_cas_blobs(&self, tenant_id: &str) -> Result<Vec<String>, FabricError> {
        let cas_prefix = format!("tenants/{tenant_id}/cas/");
        let mut to_purge = Vec::new();
        let mut deleted_hashes = Vec::new();
        {
            let mut guard = self.objects.write();
            let referenced =
                Self::collect_referenced_cas_hashes(&guard, tenant_id, self.root_dir.as_deref());
            let mut candidates: Vec<(String, String)> = guard
                .keys()
                .filter_map(|k| {
                    k.strip_prefix(&cas_prefix).and_then(|hash| {
                        let lower = hash.to_ascii_lowercase();
                        if !referenced.contains(&lower) {
                            Some((k.clone(), hash.to_string()))
                        } else {
                            None
                        }
                    })
                })
                .collect();
            if let Some(root) = self.root_dir.as_deref() {
                if let Some(cas_dir) = Self::safe_object_path(root, &cas_prefix) {
                    if let Ok(entries) = std::fs::read_dir(cas_dir) {
                        for entry in entries.flatten() {
                            if let Some(name) = entry.file_name().to_str() {
                                if Self::is_valid_sha256_hex(name)
                                    && !referenced.contains(&name.to_ascii_lowercase())
                                {
                                    let key = format!("{cas_prefix}{name}");
                                    if !candidates.iter().any(|(k, _)| k == &key) {
                                        candidates.push((key, name.to_string()));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for (key, hash) in candidates {
                let _ = guard.remove(&key);
                to_purge.push(key);
                deleted_hashes.push(hash);
            }
        }
        for key in to_purge {
            self.remove_persisted_object(&key);
        }
        Ok(deleted_hashes)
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
