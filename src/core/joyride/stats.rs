// [LAYER: CORE]
//! Cache telemetry, performance statistics, and diagnostic reporting helpers.

use crate::core::joyride::types::{
    JoyRideCacheEntry, JoyRideCacheKind, JoyRideCacheStats, JoyRideEntrySummary,
};
use std::collections::{BTreeMap, HashMap};

#[derive(Default, Clone, Copy)]
pub struct JoyRideSnapshotCounters {
    pub hit_count: u64,
    pub miss_count: u64,
    pub eviction_count: u64,
    pub stale_invalidation_count: u64,
    pub stale_reuse_prevention_count: u64,
    pub verification_cache_reuse_count: u64,
    pub pressure_trim_events: u64,
    pub emergency_trim_events: u64,
    pub rejected_admission_count: u64,
    pub rejected_unsafe_entry_count: u64,
    pub rejected_oversized_entry_count: u64,
    pub task_cleanup_count: u64,
    pub scratch_cleanup_count: u64,
    pub spill_count: u64,
    pub cache_validation_failure_count: u64,
    pub duplicate_artifact_deduplication_count: u64,
    pub cross_tenant_access_denied_count: u64,
    pub expired_sweep_count: u64,
}

/// Computes comprehensive telemetry and health statistics from cache state.
pub fn compute_joyride_stats(
    entries: &HashMap<String, JoyRideCacheEntry>,
    counters: &JoyRideSnapshotCounters,
    now: u64,
) -> JoyRideCacheStats {
    compute_joyride_stats_filtered(entries, counters, now, None)
}

/// Computes cache telemetry scoped to a single tenant (`owner_task_id`) when `tenant_filter` is set.
pub fn compute_joyride_stats_filtered(
    entries: &HashMap<String, JoyRideCacheEntry>,
    counters: &JoyRideSnapshotCounters,
    now: u64,
    tenant_filter: Option<&str>,
) -> JoyRideCacheStats {
    let visible: Vec<&JoyRideCacheEntry> = entries
        .values()
        .filter(|e| match tenant_filter {
            Some(tid) => !tid.is_empty() && e.owner_task_id == tid,
            None => true,
        })
        .collect();

    let (hit_count, miss_count) = if tenant_filter.is_some() {
        let tenant_hits: u64 = visible.iter().map(|e| e.access_count).sum();
        (tenant_hits, 0)
    } else {
        (counters.hit_count, counters.miss_count)
    };
    let total_ops = hit_count + miss_count;
    let hit_rate = if total_ops > 0 {
        hit_count as f64 / total_ops as f64
    } else {
        0.0
    };
    let miss_rate = if total_ops > 0 {
        miss_count as f64 / total_ops as f64
    } else {
        0.0
    };

    let total_memory: usize = visible.iter().map(|e| e.estimated_bytes).sum();

    let mut per_cache_mem = BTreeMap::new();
    let mut per_task_mem = BTreeMap::new();
    let mut artifact_count = 0;
    let mut total_age = 0u64;

    for e in &visible {
        let k_name = e.cache_kind.as_str().to_string();
        *per_cache_mem.entry(k_name).or_insert(0) += e.estimated_bytes;

        *per_task_mem.entry(e.owner_task_id.clone()).or_insert(0) += e.estimated_bytes;

        if e.cache_kind == JoyRideCacheKind::ScratchArtifact {
            artifact_count += 1;
        }
        total_age += now.saturating_sub(e.created_at_ms);
    }

    let entry_count = visible.len();
    let average_entry_age_ms = if entry_count > 0 {
        total_age as f64 / entry_count as f64
    } else {
        0.0
    };

    let mut summaries: Vec<JoyRideEntrySummary> = visible
        .iter()
        .map(|e| JoyRideEntrySummary {
            key: e.key.clone(),
            cache_kind: e.cache_kind,
            estimated_bytes: e.estimated_bytes,
            owner_task_id: e.owner_task_id.clone(),
            access_count: e.access_count,
            age_ms: now.saturating_sub(e.created_at_ms),
        })
        .collect();

    summaries.sort_by(|a, b| b.estimated_bytes.cmp(&a.estimated_bytes));
    let largest_entries: Vec<JoyRideEntrySummary> = summaries.iter().take(10).cloned().collect();

    summaries.sort_by(|a, b| b.access_count.cmp(&a.access_count));
    let hottest_keys: Vec<JoyRideEntrySummary> = summaries.into_iter().take(10).collect();

    let filtered = tenant_filter.is_some();
    JoyRideCacheStats {
        hit_count,
        miss_count,
        hit_rate,
        miss_rate,
        eviction_count: if filtered { 0 } else { counters.eviction_count },
        stale_invalidation_count: if filtered {
            visible.iter().filter(|e| e.stale_reason.is_some()).count() as u64
        } else {
            counters.stale_invalidation_count
        },
        memory_usage_estimate: total_memory,
        per_cache_memory_estimate: per_cache_mem,
        per_task_memory_estimate: per_task_mem,
        artifact_count,
        verification_cache_reuse_count: if filtered {
            0
        } else {
            counters.verification_cache_reuse_count
        },
        pressure_trim_events: if filtered {
            0
        } else {
            counters.pressure_trim_events
        },
        emergency_trim_events: if filtered {
            0
        } else {
            counters.emergency_trim_events
        },
        rejected_admission_count: if filtered {
            0
        } else {
            counters.rejected_admission_count
        },
        rejected_unsafe_entry_count: if filtered {
            0
        } else {
            counters.rejected_unsafe_entry_count
        },
        rejected_oversized_entry_count: if filtered {
            0
        } else {
            counters.rejected_oversized_entry_count
        },
        average_entry_age_ms,
        largest_entries,
        hottest_keys,
        stale_reuse_prevention_count: if filtered {
            0
        } else {
            counters.stale_reuse_prevention_count
        },
        task_cleanup_count: if filtered {
            0
        } else {
            counters.task_cleanup_count
        },
        scratch_cleanup_count: if filtered {
            0
        } else {
            counters.scratch_cleanup_count
        },
        spill_count: if filtered { 0 } else { counters.spill_count },
        cache_validation_failure_count: if filtered {
            0
        } else {
            counters.cache_validation_failure_count
        },
        duplicate_artifact_deduplication_count: if filtered {
            0
        } else {
            counters.duplicate_artifact_deduplication_count
        },
        cross_tenant_access_denied_count: if filtered {
            0
        } else {
            counters.cross_tenant_access_denied_count
        },
        expired_sweep_count: if filtered {
            0
        } else {
            counters.expired_sweep_count
        },
        entry_count,
    }
}
