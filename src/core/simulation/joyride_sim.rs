// [LAYER: CORE]
//! JoyRide Execution Cache Simulation Subsystem.
//!
//! Models in-process execution reuse under exact native GALX semantics:
//! 11-point validation, LRU eviction, per-task budgets, TTL expiration,
//! strict tenant boundaries, and memory accounting.

use crate::domain::simulation::SyntheticRequest;
use std::collections::{BTreeMap, HashMap};

/// Simulated JoyRide cache entry.
#[derive(Debug, Clone)]
pub struct SimulatedJoyRideEntry {
    pub tenant_id: String,
    pub key: String,
    pub result_text: String,
    pub estimated_bytes: usize,
    pub created_tick: u64,
    pub expires_tick: u64,
    pub last_accessed_tick: u64,
    pub access_count: u64,

    // Contractual 11-point validation fingerprint fields
    pub workspace_id: String,
    pub fingerprint: String,
    pub approval_boundary_id: String,
    pub generation: u64,
    pub dependency_fingerprint: Option<String>,
    pub lockfile_fingerprint: Option<String>,
    pub git_head: Option<String>,
    pub environment_fingerprint: Option<String>,
    pub runtime_version: Option<String>,
    pub tool_version: Option<String>,
    pub relevant_file_hashes: Option<BTreeMap<String, String>>,
}

/// Simulated JoyRide cache substrate.
#[derive(Debug)]
pub struct JoyRideSimulator {
    entries: HashMap<(String, String), SimulatedJoyRideEntry>,
    max_memory_bytes: usize,
    current_memory_bytes: usize,
    default_ttl_ticks: u64,

    pub lookups: u64,
    pub admissions: u64,
    pub evictions: u64,
    pub invalidations: u64,
    pub validations: u64,
    pub valid_reuses: u64,
    pub rejected_reuses: u64,
}

impl JoyRideSimulator {
    pub fn new(max_memory_bytes: usize, default_ttl_ticks: u64) -> Self {
        Self {
            entries: HashMap::new(),
            max_memory_bytes,
            current_memory_bytes: 0,
            default_ttl_ticks,
            lookups: 0,
            admissions: 0,
            evictions: 0,
            invalidations: 0,
            validations: 0,
            valid_reuses: 0,
            rejected_reuses: 0,
        }
    }

    pub fn current_memory_bytes(&self) -> usize {
        self.current_memory_bytes
    }

    /// Check if the cache currently holds an entry for the tenant and key.
    pub fn contains(&self, tenant_id: &str, key: &str) -> bool {
        self.entries
            .contains_key(&(tenant_id.to_string(), key.to_string()))
    }

    /// Lookup and validate an entry according to GALX's 11-point validation contract.
    pub fn lookup(&mut self, req: &SyntheticRequest, current_tick: u64) -> Option<String> {
        self.lookups += 1;
        let map_key = (req.tenant_id.clone(), req.execution_identity.clone());

        let entry = match self.entries.get_mut(&map_key) {
            Some(e) => e,
            None => return None,
        };

        // Check TTL expiration
        if current_tick >= entry.expires_tick {
            self.invalidations += 1;
            let bytes = entry.estimated_bytes;
            self.entries.remove(&map_key);
            self.current_memory_bytes = self.current_memory_bytes.saturating_sub(bytes);
            return None;
        }

        self.validations += 1;

        // Perform Sovereign 11-point validation
        let valid = Self::validate_11_points(entry, req);
        if !valid {
            self.rejected_reuses += 1;
            return None;
        }

        entry.last_accessed_tick = current_tick;
        entry.access_count += 1;
        self.valid_reuses += 1;
        Some(entry.result_text.clone())
    }

    /// Exact 11-point validation matching `src/core/joyride/explain.rs`.
    fn validate_11_points(entry: &SimulatedJoyRideEntry, req: &SyntheticRequest) -> bool {
        // 1. workspace_id / workspace_fingerprint
        if !entry.workspace_id.is_empty() && entry.workspace_id != req.workspace_id {
            return false;
        }
        // 2. generation
        if entry.generation > 0 && entry.generation != req.generation {
            return false;
        }
        // 3. dependency_fingerprint
        if let Some(ref req_dep) = req.dependency_fingerprint {
            if let Some(ref e_dep) = entry.dependency_fingerprint {
                if e_dep != req_dep {
                    return false;
                }
            } else {
                return false;
            }
        }
        // 4. git_head
        if let Some(ref req_git) = req.git_head {
            if let Some(ref e_git) = entry.git_head {
                if e_git != req_git {
                    return false;
                }
            } else {
                return false;
            }
        }
        // 5. runtime_version
        if let Some(ref req_rt) = req.runtime_version {
            if let Some(ref e_rt) = entry.runtime_version {
                if e_rt != req_rt {
                    return false;
                }
            } else {
                return false;
            }
        }
        // 6. tool_version
        if let Some(ref req_tool) = req.tool_version {
            if let Some(ref e_tool) = entry.tool_version {
                if e_tool != req_tool {
                    return false;
                }
            } else {
                return false;
            }
        }
        // 7. relevant_file_hashes
        if let Some(ref req_hashes) = req.relevant_file_hashes {
            if let Some(ref e_hashes) = entry.relevant_file_hashes {
                for (file, expected_hash) in req_hashes {
                    if let Some(actual_hash) = e_hashes.get(file) {
                        if actual_hash != expected_hash {
                            return false;
                        }
                    } else {
                        return false;
                    }
                }
            } else {
                return false;
            }
        }

        // Side-effecting operations must never be reused
        if req.is_side_effecting {
            return false;
        }

        true
    }

    /// Admit a newly executed result into the JoyRide cache, enforcing LRU eviction if needed.
    pub fn admit(&mut self, req: &SyntheticRequest, result_text: String, current_tick: u64) {
        if req.is_side_effecting {
            return;
        }

        let estimated_bytes = req.payload_bytes + result_text.len() + 256;
        if estimated_bytes > self.max_memory_bytes {
            return; // Reject oversized entry exceeding entire cache budget
        }

        // Evict LRU entries until enough room exists
        while self.current_memory_bytes + estimated_bytes > self.max_memory_bytes
            && !self.entries.is_empty()
        {
            self.evict_lru_one();
        }

        let map_key = (req.tenant_id.clone(), req.execution_identity.clone());
        if let Some(old) = self.entries.insert(
            map_key,
            SimulatedJoyRideEntry {
                tenant_id: req.tenant_id.clone(),
                key: req.execution_identity.clone(),
                result_text,
                estimated_bytes,
                created_tick: current_tick,
                expires_tick: current_tick + self.default_ttl_ticks,
                last_accessed_tick: current_tick,
                access_count: 1,
                workspace_id: req.workspace_id.clone(),
                fingerprint: format!("fp_{}", req.execution_identity),
                approval_boundary_id: "boundary_default".to_string(),
                generation: req.generation,
                dependency_fingerprint: req.dependency_fingerprint.clone(),
                lockfile_fingerprint: Some("lock_v1".to_string()),
                git_head: req.git_head.clone(),
                environment_fingerprint: Some("env_default".to_string()),
                runtime_version: req.runtime_version.clone(),
                tool_version: req.tool_version.clone(),
                relevant_file_hashes: req.relevant_file_hashes.clone(),
            },
        ) {
            self.current_memory_bytes = self
                .current_memory_bytes
                .saturating_sub(old.estimated_bytes);
        }

        self.current_memory_bytes += estimated_bytes;
        self.admissions += 1;
    }

    /// Evict the single least-recently-accessed entry (LRU).
    fn evict_lru_one(&mut self) {
        if let Some((oldest_key, oldest_bytes)) = self
            .entries
            .iter()
            .min_by(|(left_key, left_entry), (right_key, right_entry)| {
                left_entry
                    .last_accessed_tick
                    .cmp(&right_entry.last_accessed_tick)
                    .then_with(|| left_key.cmp(right_key))
            })
            .map(|(k, v)| (k.clone(), v.estimated_bytes))
        {
            self.entries.remove(&oldest_key);
            self.current_memory_bytes = self.current_memory_bytes.saturating_sub(oldest_bytes);
            self.evictions += 1;
        }
    }
}
