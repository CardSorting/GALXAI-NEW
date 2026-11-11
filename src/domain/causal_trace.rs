// [LAYER: DOMAIN]
//! Per-request causal evidence types. These are records, not live telemetry.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationTreatment {
    Executed,
    Eliminated,
    Deferred,
    Consolidated,
    Moved,
    Added,
    Overlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CausalOperation {
    RequestAccepted,
    NetworkIngress,
    DatabaseRead,
    CacheLookup,
    CacheHit,
    CacheMiss,
    CacheAdmission,
    CacheEviction,
    SingleFlightLeader,
    SingleFlightWaiter,
    SingleFlightBypass,
    SingleFlightTimeout,
    ProviderAttempt,
    ProviderSuccess,
    ProviderFailure,
    ProviderAvoided,
    MechanismOverlap,
    Serialization,
    ContentHash,
    CasWrite,
    CasDeduplication,
    CasReferenceUpdate,
    DatabaseWrite,
    WriteDeferred,
    WriteCoalesced,
    WriteFlush,
    QueueCoordination,
    CpuConsumption,
    MemoryRetention,
    NetworkEgress,
    Recovery,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CausalTraceRecord {
    pub request_id: String,
    pub tenant_id: String,
    pub execution_identity: String,
    pub tick: u64,
    pub operation: CausalOperation,
    pub treatment: OperationTreatment,
    pub quantity: u64,
    /// Correlates records that share one leader/result when evaluating overlap.
    pub causal_group: Option<String>,
    pub explanation: String,
}
