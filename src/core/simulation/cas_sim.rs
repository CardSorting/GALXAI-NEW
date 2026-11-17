// [LAYER: CORE]
//! Content-Addressable Storage (CAS) & Data Movement Simulation Subsystem.
//!
//! Models payload hashing, deduplication within strict tenant namespaces,
//! referential integrity, and garbage collection economics.

use crate::plumbing::crypto::sha256_hex;
use std::collections::HashMap;

#[derive(Debug, Clone)]
struct CasBlobRecord {
    pub hash_hex: String,
    pub payload: Vec<u8>,
    pub references: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CasRetrievalError {
    NotFound,
    IntegrityMismatch,
}

/// Simulated Content-Addressable Storage engine with strict tenant isolation.
#[derive(Debug, Default)]
pub struct CasSimulator {
    // Isolated per tenant: (tenant_id, sha256_hash) -> blob record
    blobs: HashMap<(String, String), CasBlobRecord>,

    pub bytes_hashed: u64,
    pub bytes_uploaded: u64,
    pub bytes_avoided: u64,
    pub storage_writes: u64,
    pub storage_reads: u64,
    pub storage_operations_avoided: u64,
    pub duplicate_blobs_detected: u64,
    pub reference_updates: u64,
    pub gc_blobs_collected: u64,
}

impl CasSimulator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn total_retained_bytes(&self) -> u64 {
        self.blobs.values().map(|b| b.payload.len() as u64).sum()
    }

    /// Store a payload without CAS (Ordinary Object Storage baseline).
    pub fn store_ordinary(&mut self, _tenant_id: &str, payload_bytes: &[u8]) {
        self.storage_writes += 1;
        self.bytes_uploaded += payload_bytes.len() as u64;
    }

    /// Store a payload using Content-Addressable Storage under strict tenant isolation.
    pub fn store_cas(
        &mut self,
        tenant_id: &str,
        payload_bytes: &[u8],
        _current_tick: u64,
    ) -> String {
        let len = payload_bytes.len();
        self.bytes_hashed += len as u64;
        let hash = sha256_hex(payload_bytes);
        let key = (tenant_id.to_string(), hash.clone());

        if let Some(record) = self.blobs.get_mut(&key) {
            // Content deduplicated within tenant! Avoid storage write and network upload
            record.references += 1;
            self.reference_updates += 1;
            self.storage_operations_avoided += 1;
            self.bytes_avoided += len as u64;
            self.duplicate_blobs_detected += 1;
        } else {
            // First time this content is seen in this tenant's namespace
            self.storage_writes += 1;
            self.bytes_uploaded += len as u64;
            self.blobs.insert(
                key,
                CasBlobRecord {
                    hash_hex: hash.clone(),
                    payload: payload_bytes.to_vec(),
                    references: 1,
                },
            );
        }

        hash
    }

    /// Retrieve and integrity-check one tenant-scoped object.
    pub fn retrieve(&mut self, tenant_id: &str, hash: &str) -> Result<Vec<u8>, CasRetrievalError> {
        self.storage_reads += 1;
        let record = self
            .blobs
            .get(&(tenant_id.to_string(), hash.to_string()))
            .ok_or(CasRetrievalError::NotFound)?;
        if record.hash_hex != sha256_hex(&record.payload) {
            return Err(CasRetrievalError::IntegrityMismatch);
        }
        Ok(record.payload.clone())
    }

    /// Apply one serialized reference increment for a tenant-scoped object.
    pub fn add_reference(&mut self, tenant_id: &str, hash: &str) -> bool {
        if let Some(record) = self
            .blobs
            .get_mut(&(tenant_id.to_string(), hash.to_string()))
        {
            record.references += 1;
            self.reference_updates += 1;
            true
        } else {
            false
        }
    }

    /// Decrement reference count and optionally remove if unreferenced.
    pub fn release_reference(&mut self, tenant_id: &str, hash: &str) {
        let key = (tenant_id.to_string(), hash.to_string());
        if let Some(record) = self.blobs.get_mut(&key) {
            record.references = record.references.saturating_sub(1);
            self.reference_updates += 1;
        }
    }

    /// Synthetic fault hook used by correctness experiments.
    pub fn inject_corruption(&mut self, tenant_id: &str, hash: &str, bytes: Vec<u8>) -> bool {
        if let Some(record) = self
            .blobs
            .get_mut(&(tenant_id.to_string(), hash.to_string()))
        {
            record.payload = bytes;
            true
        } else {
            false
        }
    }

    /// Safe garbage collection: removes unreferenced blobs for a tenant.
    pub fn garbage_collect(&mut self, tenant_id: &str) -> usize {
        let unreferenced: Vec<(String, String)> = self
            .blobs
            .iter()
            .filter(|((t, _), b)| t == tenant_id && b.references == 0)
            .map(|(k, _)| k.clone())
            .collect();

        let count = unreferenced.len();
        for k in unreferenced {
            self.blobs.remove(&k);
            self.gc_blobs_collected += 1;
        }
        count
    }

    /// Commit garbage collection atomically; an injected pre-commit failure removes nothing.
    pub fn garbage_collect_with_failure(
        &mut self,
        tenant_id: &str,
        fail_before_commit: bool,
    ) -> Result<usize, &'static str> {
        if fail_before_commit {
            return Err("simulated pre-commit GC failure");
        }
        Ok(self.garbage_collect(tenant_id))
    }
}
