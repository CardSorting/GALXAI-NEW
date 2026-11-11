// [LAYER: CORE]
//! Clairvoyant Synthetic Oracle Upper-Bound Reference Simulator.
//!
//! Pre-analyzes future arrival sequences to establish the theoretical mathematical ceiling
//! of infrastructure efficiency. Possesses clairvoyant future knowledge: only admits items
//! with verified future reuse, never caches dead keys, coordinates only true concurrent duplicates,
//! and incurs zero decision-making or observation overhead.

use std::collections::{HashMap, HashSet};

use crate::domain::simulation::SyntheticRequest;

/// Clairvoyant oracle decisions pre-computed for each request in a workload sequence.
#[derive(Debug, Clone, Default)]
pub struct OracleWorkloadAnalysis {
    /// Requests whose execution identity will be requested again within cache TTL (500 ticks).
    pub future_joyride_hits: HashSet<usize>,
    /// Requests with a previous matching result still inside the cache TTL.
    pub joyride_lookup_requests: HashSet<usize>,
    /// Requests that will have identical concurrent arrivals while executing.
    pub concurrent_duplicate_flights: HashSet<usize>,
    /// Payloads whose SHA-256 hash appears multiple times in the workload.
    pub duplicate_payloads: HashSet<usize>,
    /// Writes that can be coalesced with subsequent writes to the same identity.
    pub coalescible_writes: HashSet<usize>,
    /// Requests for identities with at least one repeated read or write in the stream.
    pub buffering_admissions: HashSet<usize>,
}

pub struct OracleSimulator;

impl OracleSimulator {
    /// Pre-analyze the entire synthetic request stream with clairvoyant future knowledge.
    pub fn pre_analyze(
        requests: &[SyntheticRequest],
        cache_ttl_ticks: u64,
    ) -> OracleWorkloadAnalysis {
        let mut analysis = OracleWorkloadAnalysis::default();
        let n = requests.len();

        // 1. Future JoyRide Hit Detection: item has at least one subsequent request within TTL
        for i in 0..n {
            let req_i = &requests[i];
            if req_i.is_side_effecting {
                continue;
            }
            for j in (i + 1)..n {
                let req_j = &requests[j];
                if req_j.arrival_tick > req_i.arrival_tick + cache_ttl_ticks {
                    break;
                }
                if req_j.tenant_id == req_i.tenant_id
                    && req_j.execution_identity == req_i.execution_identity
                {
                    analysis.future_joyride_hits.insert(i);
                    analysis.joyride_lookup_requests.insert(j);
                    break;
                }
            }
        }

        // 2. Concurrent Duplicate Flight Detection: identical keys arriving during execution window
        for i in 0..n {
            let req_i = &requests[i];
            if req_i.is_side_effecting {
                continue;
            }
            let est_finish_tick = req_i.arrival_tick + 30 + (req_i.expected_tokens as u64 / 10);
            for j in (i + 1)..n {
                let req_j = &requests[j];
                if req_j.arrival_tick >= est_finish_tick {
                    break;
                }
                if req_j.tenant_id == req_i.tenant_id
                    && req_j.execution_identity == req_i.execution_identity
                {
                    analysis.concurrent_duplicate_flights.insert(i);
                    analysis.concurrent_duplicate_flights.insert(j);
                }
            }
        }

        // 3. Duplicate Payload Analysis (CAS deduplication potential)
        let mut payload_counts: HashMap<&str, usize> = HashMap::new();
        for req in requests {
            *payload_counts.entry(req.prompt.as_str()).or_insert(0) += 1;
        }
        for (i, req) in requests.iter().enumerate() {
            if payload_counts
                .get(req.prompt.as_str())
                .copied()
                .unwrap_or(0)
                > 1
            {
                analysis.duplicate_payloads.insert(i);
            }
        }

        // 4. Coalescible Writes (multiple writes to same key)
        let mut key_last_seen: HashMap<(&str, &str), usize> = HashMap::new();
        for (i, req) in requests.iter().enumerate() {
            if let Some(prev) = key_last_seen.insert((&req.tenant_id, &req.execution_identity), i) {
                analysis.coalescible_writes.insert(prev);
                analysis.coalescible_writes.insert(i);
                analysis.buffering_admissions.insert(prev);
                analysis.buffering_admissions.insert(i);
            }
        }

        analysis
    }
}
