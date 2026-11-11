// [LAYER: CORE]
//! Virtual Resource Manager for Multi-Dimensional Capacity Simulation.
//!
//! Tracks virtual CPU units, memory occupancy, memory-time integrals, storage footprint,
//! queue capacity, and execution slots without collapsing multi-dimensional constraints.

use crate::domain::simulation::{ResourceAccounting, ResourceLimits};

/// Multi-dimensional virtual resource controller.
#[derive(Debug, Clone)]
pub struct VirtualResourceManager {
    limits: ResourceLimits,
    current_memory_bytes: u64,
    peak_memory_bytes: u64,
    total_memory_ticks: u64,
    tick_count: u64,
    memory_time_byte_ticks: u64,

    current_storage_bytes: u64,
    peak_storage_bytes: u64,

    current_concurrency: usize,
    peak_concurrency: usize,

    current_queue_depth: usize,
    peak_queue_depth: usize,

    bandwidth_used_current_tick_kb: u64,

    synthetic_cpu_units: u64,
    cpu_used_current_tick: u64,
    cpu_saturation_events: u64,

    queue_saturation_events: u64,
    memory_exhaustion_events: u64,
    backpressure_events: u64,
}

pub(super) fn sync_memory_footprint(
    resources: &mut VirtualResourceManager,
    accounted_bytes: &mut u64,
    actual_bytes: u64,
) {
    if actual_bytes > *accounted_bytes {
        resources.observe_memory_footprint(actual_bytes - *accounted_bytes);
    } else if actual_bytes < *accounted_bytes {
        resources.free_memory(*accounted_bytes - actual_bytes);
    }
    *accounted_bytes = actual_bytes;
}

impl VirtualResourceManager {
    pub fn new(limits: ResourceLimits) -> Self {
        Self {
            limits,
            current_memory_bytes: 0,
            peak_memory_bytes: 0,
            total_memory_ticks: 0,
            tick_count: 0,
            memory_time_byte_ticks: 0,
            current_storage_bytes: 0,
            peak_storage_bytes: 0,
            current_concurrency: 0,
            peak_concurrency: 0,
            current_queue_depth: 0,
            peak_queue_depth: 0,
            bandwidth_used_current_tick_kb: 0,
            synthetic_cpu_units: 0,
            cpu_used_current_tick: 0,
            cpu_saturation_events: 0,
            queue_saturation_events: 0,
            memory_exhaustion_events: 0,
            backpressure_events: 0,
        }
    }

    /// Record consumption of virtual CPU units.
    pub fn record_cpu_units(&mut self, units: u64) -> bool {
        self.synthetic_cpu_units += units;
        self.cpu_used_current_tick += units;
        if self.cpu_used_current_tick > self.limits.max_cpu_units_per_tick {
            self.cpu_saturation_events += 1;
            self.backpressure_events += 1;
            false
        } else {
            true
        }
    }

    /// Advance simulated time by `ticks`. Integrates memory-time units.
    pub fn advance_time(&mut self, ticks: u64) {
        if ticks == 0 {
            return;
        }
        self.tick_count += ticks;
        self.total_memory_ticks += self.current_memory_bytes * ticks;
        self.memory_time_byte_ticks += self.current_memory_bytes * ticks;
        self.bandwidth_used_current_tick_kb = 0; // reset bandwidth window per tick
        self.cpu_used_current_tick = 0; // reset CPU window per tick
    }

    /// Attempt to allocate memory in bytes. Returns false if budget exceeded.
    pub fn allocate_memory(&mut self, bytes: u64) -> bool {
        if self.current_memory_bytes.saturating_add(bytes) > self.limits.max_memory_bytes {
            self.memory_exhaustion_events += 1;
            return false;
        }
        self.current_memory_bytes = self.current_memory_bytes.saturating_add(bytes);
        if self.current_memory_bytes > self.peak_memory_bytes {
            self.peak_memory_bytes = self.current_memory_bytes;
        }
        true
    }

    /// Track a subsystem's observed footprint even when it exceeds the configured budget.
    pub fn observe_memory_footprint(&mut self, bytes: u64) {
        if self.current_memory_bytes.saturating_add(bytes) > self.limits.max_memory_bytes {
            self.memory_exhaustion_events += 1;
        }
        self.current_memory_bytes = self.current_memory_bytes.saturating_add(bytes);
        self.peak_memory_bytes = self.peak_memory_bytes.max(self.current_memory_bytes);
    }

    /// Release allocated memory.
    pub fn free_memory(&mut self, bytes: u64) {
        self.current_memory_bytes = self.current_memory_bytes.saturating_sub(bytes);
    }

    /// Attempt to allocate persistent object storage in bytes.
    pub fn allocate_storage(&mut self, bytes: u64) -> bool {
        if self.current_storage_bytes + bytes > self.limits.max_storage_bytes {
            self.backpressure_events += 1;
            return false;
        }
        self.current_storage_bytes += bytes;
        if self.current_storage_bytes > self.peak_storage_bytes {
            self.peak_storage_bytes = self.current_storage_bytes;
        }
        true
    }

    /// Attempt to enqueue a request into the virtual dispatch queue.
    pub fn enqueue(&mut self) -> bool {
        if self.current_queue_depth >= self.limits.max_queue_depth {
            self.queue_saturation_events += 1;
            return false;
        }
        self.current_queue_depth += 1;
        if self.current_queue_depth > self.peak_queue_depth {
            self.peak_queue_depth = self.current_queue_depth;
        }
        true
    }

    /// Dequeue a request.
    pub fn dequeue(&mut self) {
        self.current_queue_depth = self.current_queue_depth.saturating_sub(1);
    }

    /// Acquire an active concurrent execution slot.
    pub fn acquire_slot(&mut self) -> bool {
        if self.current_concurrency >= self.limits.max_concurrent_executions {
            self.backpressure_events += 1;
            return false;
        }
        self.current_concurrency += 1;
        if self.current_concurrency > self.peak_concurrency {
            self.peak_concurrency = self.current_concurrency;
        }
        true
    }

    /// Release a concurrent execution slot.
    pub fn release_slot(&mut self) {
        self.current_concurrency = self.current_concurrency.saturating_sub(1);
    }

    /// Consume network bandwidth for the current tick.
    pub fn consume_bandwidth(&mut self, bytes: u64) -> bool {
        let kb = (bytes + 1023) / 1024;
        if self.bandwidth_used_current_tick_kb + kb > self.limits.bandwidth_limit_kb_per_tick {
            self.backpressure_events += 1;
            return false;
        }
        self.bandwidth_used_current_tick_kb += kb;
        true
    }

    /// Generate snapshot of resource metrics.
    pub fn snapshot(&self) -> ResourceAccounting {
        let average_memory = if self.tick_count > 0 {
            self.total_memory_ticks / self.tick_count
        } else {
            self.current_memory_bytes
        };

        ResourceAccounting {
            peak_memory_bytes: self.peak_memory_bytes,
            average_memory_bytes: average_memory,
            memory_time_byte_ticks: self.memory_time_byte_ticks,
            peak_storage_bytes: self.peak_storage_bytes,
            peak_concurrency: self.peak_concurrency,
            peak_queue_depth: self.peak_queue_depth,
            queue_saturation_events: self.queue_saturation_events,
            memory_exhaustion_events: self.memory_exhaustion_events,
            backpressure_events: self.backpressure_events,
            synthetic_cpu_units: self.synthetic_cpu_units,
            cpu_saturation_events: self.cpu_saturation_events,
            decision_cpu_units: 0,
        }
    }
}
