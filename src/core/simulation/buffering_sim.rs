// [LAYER: CORE]
//! BroccoliDB Storage Buffering & Write-Behind Simulation Subsystem.
//!
//! Models write buffering, write coalescing, read-through caching, batch persistence,
//! and durability exposure intervals without conflating deferred operations with avoided ones.

use std::collections::HashMap;

use crate::domain::simulation::ExecutionStrategy;

/// Configurable buffering and persistence strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferingMode {
    /// Immediate persistence (Baseline direct execution).
    Immediate,
    /// Fixed-size batching (flushes every N writes).
    FixedBatch(usize),
    /// Time-based batching (flushes every T ticks).
    TimeInterval(u64),
    /// Adaptive hybrid batching (size threshold or time interval).
    Adaptive {
        batch_threshold: usize,
        interval_ticks: u64,
    },
}

impl BufferingMode {
    pub(super) fn for_strategy(strategy: ExecutionStrategy) -> Self {
        if strategy.fixed_write_buffering()
            || matches!(
                strategy,
                ExecutionStrategy::AdaptiveGalx
                    | ExecutionStrategy::PredictiveEconomic
                    | ExecutionStrategy::PredictiveHysteresis
                    | ExecutionStrategy::OracleUpperBound
            )
        {
            Self::Adaptive {
                batch_threshold: 10,
                interval_ticks: 20,
            }
        } else {
            Self::Immediate
        }
    }
}

#[derive(Debug, Clone)]
struct BufferedWrite {
    pub payload: String,
    pub buffered_at_tick: u64,
    pub bytes: usize,
}

/// Simulated BroccoliDB buffered write engine.
#[derive(Debug)]
pub struct BroccoliBufferingSimulator {
    mode: BufferingMode,
    buffered_writes: HashMap<(String, String), BufferedWrite>,
    read_cache: HashMap<(String, String), String>,
    last_flush_tick: u64,
    max_memory_bytes: usize,
    current_memory_bytes: usize,
    read_cache_memory_bytes: usize,

    // Accounting metrics
    pub persisted_writes: u64,
    pub immediate_writes: u64,
    pub writes_coalesced: u64,
    pub duplicate_reads_eliminated: u64,
    pub database_reads: u64,
    pub flushes_performed: u64,
    pub current_deferred_operations: u64,
    pub total_operations_deferred: u64,
    pub max_durability_exposure_ticks: u64,
}

impl BroccoliBufferingSimulator {
    pub fn new(mode: BufferingMode, max_memory_bytes: usize) -> Self {
        Self {
            mode,
            buffered_writes: HashMap::new(),
            read_cache: HashMap::new(),
            last_flush_tick: 0,
            max_memory_bytes,
            current_memory_bytes: 0,
            read_cache_memory_bytes: 0,
            persisted_writes: 0,
            immediate_writes: 0,
            writes_coalesced: 0,
            duplicate_reads_eliminated: 0,
            database_reads: 0,
            flushes_performed: 0,
            current_deferred_operations: 0,
            total_operations_deferred: 0,
            max_durability_exposure_ticks: 0,
        }
    }

    pub fn current_memory_bytes(&self) -> usize {
        self.current_memory_bytes
    }

    /// Execute a write operation under the configured buffering strategy.
    pub fn write(&mut self, tenant_id: &str, key: &str, payload: String, current_tick: u64) {
        if matches!(self.mode, BufferingMode::Immediate) {
            self.persisted_writes += 1;
            return;
        }

        let map_key = (tenant_id.to_string(), key.to_string());
        let write_bytes = estimate_entry_bytes(tenant_id, key, &payload);

        if let Some(existing) = self.buffered_writes.get_mut(&map_key) {
            // Write coalescing: multiple writes to the same key before flush collapse into 1 write
            self.writes_coalesced += 1;
            self.current_memory_bytes =
                self.current_memory_bytes.saturating_sub(existing.bytes) + write_bytes;
            existing.payload = payload.clone();
            existing.bytes = write_bytes;
        } else {
            // New deferred write
            self.current_deferred_operations += 1;
            self.total_operations_deferred += 1;
            self.current_memory_bytes += write_bytes;
            self.buffered_writes.insert(
                map_key.clone(),
                BufferedWrite {
                    payload: payload.clone(),
                    buffered_at_tick: current_tick,
                    bytes: write_bytes,
                },
            );
        }

        self.insert_read_cache(map_key, payload);

        // Check flush triggers
        let should_flush = match self.mode {
            BufferingMode::Immediate => false,
            BufferingMode::FixedBatch(threshold) => self.buffered_writes.len() >= threshold,
            BufferingMode::TimeInterval(interval) => {
                current_tick.saturating_sub(self.last_flush_tick) >= interval
            }
            BufferingMode::Adaptive {
                batch_threshold,
                interval_ticks,
            } => {
                self.buffered_writes.len() >= batch_threshold
                    || current_tick.saturating_sub(self.last_flush_tick) >= interval_ticks
                    || self.current_memory_bytes >= self.max_memory_bytes
            }
        };

        if should_flush {
            self.flush(current_tick);
        }
    }

    /// Read-through caching: read from buffer or cache if present, else read from database.
    pub fn read(&mut self, tenant_id: &str, key: &str) -> String {
        if matches!(self.mode, BufferingMode::Immediate) {
            self.database_reads += 1;
            return format!("data_{tenant_id}_{key}");
        }

        let map_key = (tenant_id.to_string(), key.to_string());

        // 1. Read from unpersisted write buffer
        if let Some(bw) = self.buffered_writes.get(&map_key) {
            self.duplicate_reads_eliminated += 1;
            return bw.payload.clone();
        }

        // 2. Read from read cache
        if let Some(cached) = self.read_cache.get(&map_key) {
            self.duplicate_reads_eliminated += 1;
            return cached.clone();
        }

        // 3. Database read
        self.database_reads += 1;
        let fetched = format!("data_{tenant_id}_{key}");
        self.insert_read_cache(map_key, fetched.clone());
        fetched
    }

    /// Perform a database read without consulting or warming the local read cache.
    pub fn read_direct(&mut self, tenant_id: &str, key: &str) -> String {
        self.database_reads += 1;
        format!("data_{tenant_id}_{key}")
    }

    /// Record a write that bypasses the volatile write buffer and persists immediately.
    pub fn write_direct(&mut self) {
        self.persisted_writes += 1;
        self.immediate_writes += 1;
    }

    fn insert_read_cache(&mut self, key: (String, String), value: String) {
        if let Some(previous) = self.read_cache.remove(&key) {
            let bytes = estimate_entry_bytes(&key.0, &key.1, &previous);
            self.read_cache_memory_bytes = self.read_cache_memory_bytes.saturating_sub(bytes);
            self.current_memory_bytes = self.current_memory_bytes.saturating_sub(bytes);
        }
        let bytes = estimate_entry_bytes(&key.0, &key.1, &value);
        self.read_cache_memory_bytes = self.read_cache_memory_bytes.saturating_add(bytes);
        self.current_memory_bytes = self.current_memory_bytes.saturating_add(bytes);
        self.read_cache.insert(key, value);
    }

    /// Advance time and evaluate time-interval flushes.
    pub fn advance_time(&mut self, current_tick: u64) {
        let should_flush = match self.mode {
            BufferingMode::TimeInterval(interval) => {
                current_tick.saturating_sub(self.last_flush_tick) >= interval
            }
            BufferingMode::Adaptive { interval_ticks, .. } => {
                !self.buffered_writes.is_empty()
                    && current_tick.saturating_sub(self.last_flush_tick) >= interval_ticks
            }
            _ => false,
        };

        if should_flush {
            self.flush(current_tick);
        }
    }

    /// Flush all buffered writes to persistent storage.
    pub fn flush(&mut self, current_tick: u64) {
        if self.buffered_writes.is_empty() {
            self.last_flush_tick = current_tick;
            return;
        }

        for (_, write) in self.buffered_writes.drain() {
            let exposure = current_tick.saturating_sub(write.buffered_at_tick);
            if exposure > self.max_durability_exposure_ticks {
                self.max_durability_exposure_ticks = exposure;
            }
        }

        // A batched flush performs 1 persistent database batch write
        self.persisted_writes += 1;
        self.flushes_performed += 1;
        self.current_deferred_operations = 0;
        self.current_memory_bytes = self.read_cache_memory_bytes;
        self.last_flush_tick = current_tick;
    }
}

fn estimate_entry_bytes(tenant_id: &str, key: &str, value: &str) -> usize {
    tenant_id
        .len()
        .saturating_add(key.len())
        .saturating_add(value.len())
        .saturating_add(64)
}
