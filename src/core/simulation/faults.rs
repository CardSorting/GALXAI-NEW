// [LAYER: CORE]
//! Deterministic Fault Injection Framework for Zenith Commission 7.
//!
//! Models controlled adversarial failure conditions including provider timeouts,
//! storage persistence failures, leader thread panics, leader disappearances,
//! stale cache entries, and late completions.

use crate::domain::simulation::FaultInjectionConfig;
use crate::plumbing::prng::DeterministicPrng;

/// Deterministic failure injector.
pub struct FaultInjector {
    config: FaultInjectionConfig,
    rng: DeterministicPrng,
}

impl FaultInjector {
    pub fn new(config: FaultInjectionConfig, seed: u64) -> Self {
        Self {
            config,
            rng: DeterministicPrng::new(seed ^ 0xDEADBEEFCAFE),
        }
    }

    /// Check if provider invocation should encounter a timeout (returns Unknown status).
    pub fn should_provider_timeout(&mut self) -> bool {
        if !self.config.enabled {
            return false;
        }
        self.rng.gen_bool(self.config.provider_timeout_rate)
    }

    /// Check if storage write operation should fail.
    pub fn should_storage_fail(&mut self) -> bool {
        if !self.config.enabled {
            return false;
        }
        self.rng.gen_bool(self.config.storage_write_failure_rate)
    }

    /// Check if a single-flight leader thread should panic.
    pub fn should_leader_panic(&mut self) -> bool {
        if !self.config.enabled {
            return false;
        }
        self.rng.gen_bool(self.config.leader_panic_rate)
    }

    /// Check if a single-flight leader should disappear without completing.
    pub fn should_leader_disappear(&mut self) -> bool {
        if !self.config.enabled {
            return false;
        }
        self.rng.gen_bool(self.config.leader_disappearance_rate)
    }

    /// Check if a cache entry should be marked stale or invalid.
    pub fn should_stale_cache(&mut self) -> bool {
        if !self.config.enabled {
            return false;
        }
        self.rng.gen_bool(self.config.stale_cache_rate)
    }

    /// Check if completion response arrives late after flight eviction.
    pub fn should_late_completion(&mut self) -> bool {
        if !self.config.enabled {
            return false;
        }
        self.rng.gen_bool(self.config.late_completion_rate)
    }

    /// Check if memory exhaustion should be simulated.
    pub fn should_memory_exhaust(&mut self) -> bool {
        if !self.config.enabled {
            return false;
        }
        self.rng.gen_bool(self.config.memory_exhaustion_rate)
    }

    /// Deterministic check whether an ambiguous execution reconciles successfully.
    pub fn should_reconcile(&mut self) -> bool {
        self.rng.gen_bool(0.60) // 60% standard reconciliation recovery rate
    }
}
