// [LAYER: CORE]
//! Targeted synthetic recovery, retrieval, integrity, reference, and collection checks.

use std::collections::{HashMap, HashSet};

use crate::core::simulation::buffering_sim::{BroccoliBufferingSimulator, BufferingMode};
use crate::core::simulation::cas_sim::{CasRetrievalError, CasSimulator};
use crate::domain::composition::{
    BroccoliDbCorrectnessResult, CasCorrectnessResult, MechanismCorrectnessReport,
};

#[derive(Clone)]
struct JournalRecord {
    sequence: u64,
    tenant: String,
    key: String,
    value: String,
    tick: u64,
}

#[derive(Default)]
struct BroccoliRecoveryHarness {
    next_sequence: u64,
    journal: Vec<JournalRecord>,
    buffered: HashMap<(String, String), JournalRecord>,
    committed: HashMap<(String, String), JournalRecord>,
    applied_batches: HashSet<u64>,
    flush_applied_sequence_order: Vec<u64>,
    replayed_records: usize,
}

impl BroccoliRecoveryHarness {
    fn write(&mut self, tenant: &str, key: &str, value: &str, tick: u64) {
        self.next_sequence += 1;
        let record = JournalRecord {
            sequence: self.next_sequence,
            tenant: tenant.to_string(),
            key: key.to_string(),
            value: value.to_string(),
            tick,
        };
        self.journal.push(record.clone());
        self.buffered
            .insert((tenant.to_string(), key.to_string()), record);
    }

    fn read(&self, tenant: &str, key: &str) -> Option<&str> {
        let key = (tenant.to_string(), key.to_string());
        self.buffered
            .get(&key)
            .or_else(|| self.committed.get(&key))
            .map(|record| record.value.as_str())
    }

    fn flush(&mut self, batch_id: u64, fail_before_commit: bool) -> Result<bool, ()> {
        if self.applied_batches.contains(&batch_id) {
            return Ok(false);
        }
        if fail_before_commit {
            return Err(());
        }
        let mut records: Vec<_> = self.buffered.values().cloned().collect();
        records.sort_by_key(|record| record.sequence);
        for record in records {
            self.flush_applied_sequence_order.push(record.sequence);
            let key = (record.tenant.clone(), record.key.clone());
            let should_apply = self
                .committed
                .get(&key)
                .map(|existing| record.sequence > existing.sequence)
                .unwrap_or(true);
            if should_apply {
                self.committed.insert(key, record);
            }
        }
        self.buffered.clear();
        self.applied_batches.insert(batch_id);
        Ok(true)
    }

    fn crash(&mut self, current_tick: u64) -> u64 {
        let exposure = self
            .buffered
            .values()
            .map(|record| current_tick.saturating_sub(record.tick))
            .max()
            .unwrap_or(0);
        self.buffered.clear();
        exposure
    }

    fn restart_and_replay(&mut self) {
        for record in &self.journal {
            let key = (record.tenant.clone(), record.key.clone());
            let should_apply = self
                .committed
                .get(&key)
                .map(|existing| record.sequence > existing.sequence)
                .unwrap_or(true);
            if should_apply {
                self.committed.insert(key, record.clone());
                self.replayed_records += 1;
            }
        }
        self.journal.clear();
    }
}

/// Run the Commission 10 correctness traces without external I/O.
pub fn run_mechanism_correctness_suite() -> MechanismCorrectnessReport {
    let mut buffer = BroccoliBufferingSimulator::new(
        BufferingMode::Adaptive {
            batch_threshold: 10,
            interval_ticks: 20,
        },
        64 * 1024,
    );
    buffer.write("tenant_a", "key", "old".to_string(), 1);
    buffer.write("tenant_a", "key", "latest".to_string(), 3);
    let read_through_pending_write = buffer.read("tenant_a", "key") == "latest";
    let write_coalescing_preserves_latest = buffer.writes_coalesced == 1;

    let mut recovery = BroccoliRecoveryHarness::default();
    recovery.write("tenant_a", "key", "old", 1);
    recovery.write("tenant_a", "key", "latest", 3);
    let failed_flush_is_atomic =
        recovery.flush(7, true).is_err() && recovery.read("tenant_a", "key") == Some("latest");
    let durability_exposure_ticks = recovery.crash(9);
    recovery.restart_and_replay();
    let crash_replay_restores_latest = recovery.read("tenant_a", "key") == Some("latest");
    let first_flush = recovery.flush(8, false).unwrap_or(false);
    let duplicate_flush_prevented = first_flush && recovery.flush(8, false) == Ok(false);
    let mut ordered_flush = BroccoliRecoveryHarness::default();
    ordered_flush.write("tenant_a", "first", "one", 4);
    ordered_flush.write("tenant_a", "second", "two", 5);
    let flush_ordering_preserves_sequence = ordered_flush.flush(9, false) == Ok(true)
        && ordered_flush.flush_applied_sequence_order == [1, 2];
    let broccoli_db = BroccoliDbCorrectnessResult {
        read_through_pending_write,
        write_coalescing_preserves_latest,
        flush_ordering_preserves_sequence,
        crash_replay_restores_latest,
        duplicate_flush_prevented,
        failed_flush_is_atomic,
        durability_exposure_ticks,
        replayed_records: recovery.replayed_records,
    };

    let mut cas = CasSimulator::new();
    let payload = b"tenant-scoped content";
    let hash = cas.store_cas("tenant_a", payload, 1);
    let retrieval_round_trip = cas.retrieve("tenant_a", &hash).as_deref() == Ok(payload.as_slice());
    let tenant_isolation_preserved =
        cas.retrieve("tenant_b", &hash) == Err(CasRetrievalError::NotFound);
    let integrity_mismatch_detected = cas.inject_corruption("tenant_a", &hash, b"corrupt".to_vec())
        && cas.retrieve("tenant_a", &hash) == Err(CasRetrievalError::IntegrityMismatch);

    let mut references = CasSimulator::new();
    let ref_hash = references.store_cas("tenant_a", b"reference-counted", 1);
    let ref_updates_ok = references.add_reference("tenant_a", &ref_hash)
        && references.add_reference("tenant_a", &ref_hash);
    references.release_reference("tenant_a", &ref_hash);
    references.release_reference("tenant_a", &ref_hash);
    references.release_reference("tenant_a", &ref_hash);
    let reference_interleaving_count = references.reference_updates as usize;

    let mut gc = CasSimulator::new();
    let orphan_hash = gc.store_cas("tenant_a", b"orphan", 1);
    gc.release_reference("tenant_a", &orphan_hash);
    let orphan_retrievable_before_gc = gc.retrieve("tenant_a", &orphan_hash).is_ok();
    let failed_gc_is_atomic = gc.garbage_collect_with_failure("tenant_a", true).is_err()
        && gc.retrieve("tenant_a", &orphan_hash).is_ok();
    let gc_blobs_collected = gc
        .garbage_collect_with_failure("tenant_a", false)
        .unwrap_or(0) as u64;
    let gc_removed_orphan = gc_blobs_collected == 1
        && gc.retrieve("tenant_a", &orphan_hash) == Err(CasRetrievalError::NotFound);
    let cas_result = CasCorrectnessResult {
        retrieval_round_trip,
        integrity_mismatch_detected,
        tenant_isolation_preserved,
        reference_interleaving_count,
        orphan_retrievable_before_gc,
        gc_removed_orphan,
        failed_gc_is_atomic,
        storage_reads: cas.storage_reads + gc.storage_reads,
        gc_blobs_collected: gc.gc_blobs_collected,
    };

    let broccoli_ok = broccoli_db.read_through_pending_write
        && broccoli_db.write_coalescing_preserves_latest
        && broccoli_db.flush_ordering_preserves_sequence
        && broccoli_db.crash_replay_restores_latest
        && broccoli_db.duplicate_flush_prevented
        && broccoli_db.failed_flush_is_atomic;
    let cas_ok = cas_result.retrieval_round_trip
        && cas_result.integrity_mismatch_detected
        && cas_result.tenant_isolation_preserved
        && ref_updates_ok
        && cas_result.orphan_retrievable_before_gc
        && cas_result.gc_removed_orphan
        && cas_result.failed_gc_is_atomic;
    MechanismCorrectnessReport {
        synthetic_only: true,
        broccoli_db,
        cas: cas_result,
        all_checks_passed: broccoli_ok && cas_ok,
        limitations: vec![
            "BroccoliDB crash replay uses a deterministic in-memory journal harness; it is not a production persistence integration.".to_string(),
            "Concurrent CAS reference operations are applied in a deterministic serialized interleaving, not stressed with native threads.".to_string(),
        ],
    }
}
