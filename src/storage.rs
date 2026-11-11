// [LAYER: INFRASTRUCTURE]
use std::collections::HashMap;
use chrono::Utc;

use crate::crypto::sha256_hex;
use crate::domain::interfaces::IR2ObjectStore;
use crate::domain::types::{
    ChatMessage, FabricError, NormalizedResult, ProviderKind, ResultManifest, RunEvent,
    RunStatus, UsageRecord,
};
use crate::plumbing::sync::SharedState;

/// R2 Object Store abstraction representing Cloudflare R2 with strong read-after-write
/// consistency and conditional write semantics (`put_if_absent`).
#[derive(Clone, Default)]
pub struct R2ObjectStore {
    objects: SharedState<HashMap<String, Vec<u8>>>,
}

impl R2ObjectStore {
    pub fn new() -> Self {
        Self::default()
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
    pub fn get_cas_blob(&self, tenant_id: &str, expected_hash: &str) -> Result<Vec<u8>, FabricError> {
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

    pub fn put_bytes(&self, key: &str, data: Vec<u8>) {
        let mut guard = self.objects.write();
        guard.insert(key.to_string(), data);
    }

    /// Conditional write: only stores if the key does not already exist (immutable event segments).
    pub fn put_if_absent(&self, key: &str, data: Vec<u8>) -> bool {
        let mut guard = self.objects.write();
        if guard.contains_key(key) {
            false
        } else {
            guard.insert(key.to_string(), data);
            true
        }
    }

    pub fn get_bytes(&self, key: &str) -> Result<Vec<u8>, FabricError> {
        let guard = self.objects.read();
        guard
            .get(key)
            .cloned()
            .ok_or_else(|| FabricError::ArtifactNotFound(key.to_string()))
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
        let cas_key = Self::cas_key(tenant_id, &checksum);
        self.put_if_absent(&cas_key, bytes);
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

    pub fn store_event_segment(
        &self,
        tenant_id: &str,
        run_id: &str,
        event: &RunEvent,
    ) -> Result<String, FabricError> {
        let key = Self::event_segment_key(tenant_id, run_id, event.id);
        let bytes = serde_json::to_vec_pretty(event)
            .map_err(|e| FabricError::BadRequest(e.to_string()))?;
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
        let res: NormalizedResult = serde_json::from_slice(&bytes)
            .map_err(|e| FabricError::BadRequest(e.to_string()))?;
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
        let manifest: ResultManifest = serde_json::from_slice(&bytes)
            .map_err(|e| FabricError::BadRequest(e.to_string()))?;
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
}

