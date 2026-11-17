// [LAYER: DOMAIN]
//! Submodule 1 of `simulation` domain types (0% I/O).
#![allow(unused_imports)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Workload distribution patterns supported by the synthetic generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkloadPattern {
    /// Workload A: Broad distribution across unique execution identities (low locality).
    UniformRandom,
    /// Workload B: Small population receiving repeated requests (maximum reuse potential).
    HighlyRepetitive,
    /// Workload C: Power-law / Zipfian skew where popular keys dominate traffic.
    Zipfian,
    /// Workload D: Concentrated bursts followed by quiet intervals (tests buffering/queuing).
    Bursty,
    /// Workload E: Concurrent identical requests arriving simultaneously (single-flight hot keys).
    ConcurrentHotKeys,
    /// Workload F: Multiple synthetic tenants with overlapping payloads and strict boundaries.
    MultiTenant,
    /// Workload G: Varied payload sizes (small, medium, large, huge) testing CAS economics.
    LargePayload,
    /// Workload H: Rapidly changing execution identities testing admission and LRU eviction.
    HighChurn,
    /// Workload I: Mixed traffic combining repeated keys, bursts, hot keys, and multi-tenancy.
    Mixed,
    /// Workload J: Fault-heavy traffic with stale entries, timeouts, and concurrent recovery.
    Adversarial,
}

impl WorkloadPattern {
    pub fn name(&self) -> &'static str {
        match self {
            Self::UniformRandom => "Workload A (Uniform Random)",
            Self::HighlyRepetitive => "Workload B (Highly Repetitive)",
            Self::Zipfian => "Workload C (Zipfian Distribution)",
            Self::Bursty => "Workload D (Bursty Traffic)",
            Self::ConcurrentHotKeys => "Workload E (Concurrent Hot Keys)",
            Self::MultiTenant => "Workload F (Multi-Tenant Isolation)",
            Self::LargePayload => "Workload G (Large Payload)",
            Self::HighChurn => "Workload H (High Churn)",
            Self::Mixed => "Workload I (Mixed Workload)",
            Self::Adversarial => "Workload J (Adversarial Faults)",
        }
    }
}

/// Execution strategies evaluated against equivalent workloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStrategy {
    /// Strategy A: Direct execution without JoyRide, single-flight, or CAS buffering.
    DirectExecution,
    /// Strategy B: In-process JoyRide execution cache reuse only.
    JoyRideOnly,
    /// Strategy C: Single-flight concurrent request deduplication only.
    SingleFlightOnly,
    /// Commission 9: BroccoliDB buffering and read-through without CAS.
    BroccoliDbOnly,
    /// Commission 9: Content-addressed storage without write buffering.
    CasOnly,
    /// Commission 9: JoyRide and single-flight coordination.
    JoyRideSingleFlightOnly,
    /// Commission 9: JoyRide with BroccoliDB buffering, without CAS or single-flight.
    JoyRideBroccoliDb,
    /// Commission 10: JoyRide with CAS only.
    JoyRideCas,
    /// Commission 9: Single-flight with BroccoliDB buffering, without JoyRide or CAS.
    SingleFlightBroccoliDb,
    /// Commission 10: Single-flight with CAS only.
    SingleFlightCas,
    /// Commission 9: JoyRide, single-flight, and BroccoliDB buffering, without CAS.
    JoyRideSingleFlightBroccoliDb,
    /// Commission 9: BroccoliDB buffering combined with CAS.
    BroccoliDbCas,
    /// Strategy D: Content-addressable storage reuse and write buffering only.
    CasAndBuffering,
    /// Strategy E: All optimization mechanisms enabled concurrently.
    FullGalx,
    /// Strategy F: Adaptive dynamic strategy selection based on workload signals.
    AdaptiveGalx,
    /// Strategy G / D: Dynamic admission based on net economic value estimation.
    PredictiveEconomic,
    /// Strategy H / E: Predictive policy with hysteresis, drift detection, and cooldown stability.
    PredictiveHysteresis,
    /// Strategy I / F: Synthetic clairvoyant reference with zero decision overhead (Theoretical Upper Bound).
    OracleUpperBound,
    /// Commission 10: Shared mechanisms with tenant-specific admission strategies.
    TenantScopedComposition,
}

impl ExecutionStrategy {
    pub const fn fixed_joyride(self) -> bool {
        matches!(
            self,
            Self::JoyRideOnly
                | Self::JoyRideSingleFlightOnly
                | Self::JoyRideBroccoliDb
                | Self::JoyRideCas
                | Self::JoyRideSingleFlightBroccoliDb
                | Self::FullGalx
        )
    }

    pub const fn fixed_single_flight(self) -> bool {
        matches!(
            self,
            Self::SingleFlightOnly
                | Self::JoyRideSingleFlightOnly
                | Self::SingleFlightBroccoliDb
                | Self::SingleFlightCas
                | Self::JoyRideSingleFlightBroccoliDb
                | Self::FullGalx
        )
    }

    pub const fn fixed_write_buffering(self) -> bool {
        matches!(
            self,
            Self::CasAndBuffering
                | Self::BroccoliDbOnly
                | Self::JoyRideBroccoliDb
                | Self::SingleFlightBroccoliDb
                | Self::JoyRideSingleFlightBroccoliDb
                | Self::BroccoliDbCas
                | Self::FullGalx
        )
    }

    pub const fn fixed_cas(self) -> bool {
        matches!(
            self,
            Self::CasAndBuffering
                | Self::CasOnly
                | Self::JoyRideCas
                | Self::SingleFlightCas
                | Self::BroccoliDbCas
                | Self::FullGalx
        )
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::DirectExecution => "Strategy A (Direct Execution)",
            Self::JoyRideOnly => "Commission 7: JoyRide Only",
            Self::SingleFlightOnly => "Commission 7: Single-Flight Only",
            Self::BroccoliDbOnly => "Commission 9: BroccoliDB Only",
            Self::CasOnly => "Commission 9: CAS Only",
            Self::JoyRideSingleFlightOnly => "Commission 9: JoyRide + Single-Flight",
            Self::JoyRideBroccoliDb => "Commission 9: JoyRide + BroccoliDB",
            Self::JoyRideCas => "Commission 10: JoyRide + CAS",
            Self::SingleFlightBroccoliDb => "Commission 9: Single-Flight + BroccoliDB",
            Self::SingleFlightCas => "Commission 10: Single-Flight + CAS",
            Self::JoyRideSingleFlightBroccoliDb => {
                "Commission 9: JoyRide + Single-Flight + BroccoliDB"
            }
            Self::BroccoliDbCas => "Commission 9: BroccoliDB + CAS",
            Self::CasAndBuffering => "Commission 7: CAS and Buffering",
            Self::FullGalx => "Strategy B (Fixed Full GALX)",
            Self::AdaptiveGalx => "Strategy C (Existing Adaptive Heuristics)",
            Self::PredictiveEconomic => "Strategy D (Predictive Economic Policy)",
            Self::PredictiveHysteresis => "Strategy E (Predictive Policy with Hysteresis)",
            Self::OracleUpperBound => "Strategy F (Oracle Upper Bound)",
            Self::TenantScopedComposition => "Commission 10: Shared Mechanisms / Tenant Admission",
        }
    }
}

/// Standard synthetic cost profiles for sensitivity and economic analysis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostProfileKind {
    ProviderExpensive,
    NetworkExpensive,
    StorageExpensive,
    MemoryConstrained,
    ComputeConstrained,
    #[default]
    Balanced,
    HighConcurrency,
    Custom,
}
