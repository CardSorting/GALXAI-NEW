// [LAYER: INFRASTRUCTURE]
//! Content-Addressable Storage (CAS) operations and O(N) garbage collection on `R2ObjectStore`.

use std::collections::HashSet;

use crate::crypto::sha256_hex;
use crate::domain::interfaces::IR2ObjectStore;
use crate::domain::types::{FabricError, ResultManifest};
use crate::infrastructure::r2_coherence::run_cf_blocking;
use crate::storage::R2ObjectStore;

impl R2ObjectStore {
    pub fn cas_key(tenant_id: &str, hash_hex: &str) -> String {
        format!("tenants/{tenant_id}/cas/{}", hash_hex.to_ascii_lowercase())
    }

    /// Check if a hash string is a valid 64-character hex SHA-256 digest.
    pub fn is_valid_sha256_hex(h: &str) -> bool {
        crate::crypto::is_valid_sha256_hex(h)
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
                        self.objects.write().insert(key.clone(), b.clone());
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

    /// Collects all lowercase CAS hashes referenced by any tenant run manifest in a single O(N) pass.
    fn collect_referenced_cas_hashes(
        objects: &std::collections::HashMap<String, Vec<u8>>,
        tenant_id: &str,
    ) -> HashSet<String> {
        let prefix = format!("tenants/{tenant_id}/runs/");
        let mut referenced = HashSet::new();
        for (k, v) in objects.iter() {
            if k.starts_with(&prefix) && k.ends_with("/manifest.json") {
                if let Ok(manifest) = serde_json::from_slice::<ResultManifest>(v) {
                    referenced.insert(manifest.input_checksum_sha256.to_ascii_lowercase());
                    referenced.insert(manifest.result_checksum_sha256.to_ascii_lowercase());
                }
            }
        }
        referenced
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
    /// Rejects deletion with `BadRequest` if the blob is actively referenced by a run manifest.
    pub fn delete_cas_blob(&self, tenant_id: &str, hash_hex: &str) -> Result<bool, FabricError> {
        if !Self::is_valid_sha256_hex(hash_hex) {
            return Err(FabricError::BadRequest(format!(
                "invalid CAS SHA-256 hash format: {hash_hex}"
            )));
        }
        let hash_lower = hash_hex.to_ascii_lowercase();
        let key = Self::cas_key(tenant_id, &hash_lower);
        let removed = {
            let mut guard = self.objects.write();
            let prefix = format!("tenants/{tenant_id}/runs/");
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
                            return Err(FabricError::BadRequest(format!(
                                "cannot delete CAS blob '{hash_hex}': actively referenced by tenant run manifest"
                            )));
                        }
                    }
                }
            }
            guard.remove(&key).is_some()
        };
        if removed {
            self.remove_persisted_object(&key);
        }
        Ok(removed)
    }

    /// Single-pass O(N) garbage collection: collects all referenced hashes across tenant manifests,
    /// removes unreferenced CAS blobs atomically in memory, and then purges persisted copies outside
    /// the write lock.
    pub fn garbage_collect_cas_blobs(&self, tenant_id: &str) -> Result<Vec<String>, FabricError> {
        let cas_prefix = format!("tenants/{tenant_id}/cas/");
        let mut to_purge = Vec::new();
        let mut deleted_hashes = Vec::new();
        {
            let mut guard = self.objects.write();
            let referenced = Self::collect_referenced_cas_hashes(&guard, tenant_id);
            let candidates: Vec<(String, String)> = guard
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
            for (key, hash) in candidates {
                if guard.remove(&key).is_some() {
                    to_purge.push(key);
                    deleted_hashes.push(hash);
                }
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
