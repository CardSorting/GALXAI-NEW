// [LAYER: DOMAIN]
//! Correctness and durability outcomes for synthetic mechanism traces.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BroccoliDbCorrectnessResult {
    pub read_through_pending_write: bool,
    pub write_coalescing_preserves_latest: bool,
    pub flush_ordering_preserves_sequence: bool,
    pub crash_replay_restores_latest: bool,
    pub duplicate_flush_prevented: bool,
    pub failed_flush_is_atomic: bool,
    pub durability_exposure_ticks: u64,
    pub replayed_records: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CasCorrectnessResult {
    pub retrieval_round_trip: bool,
    pub integrity_mismatch_detected: bool,
    pub tenant_isolation_preserved: bool,
    pub reference_interleaving_count: usize,
    pub orphan_retrievable_before_gc: bool,
    pub gc_removed_orphan: bool,
    pub failed_gc_is_atomic: bool,
    pub storage_reads: u64,
    pub gc_blobs_collected: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MechanismCorrectnessReport {
    pub synthetic_only: bool,
    pub broccoli_db: BroccoliDbCorrectnessResult,
    pub cas: CasCorrectnessResult,
    pub all_checks_passed: bool,
    pub limitations: Vec<String>,
}
