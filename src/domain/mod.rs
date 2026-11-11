// [LAYER: DOMAIN]
//! Domain Layer Barrel — Pure DDD Aggregates, Entities, Value Objects, Specifications, Domain Events,
//! formal Contractual Sovereignty interfaces (`I*`), and pure type models.
//!
//! Zero dependencies on Core, Infrastructure, or UI.

pub mod errors;
pub mod identity;
pub mod interfaces;
pub mod pool;
pub mod run;
pub mod shard;
pub mod specifications;
pub mod types;

pub use errors::FabricError;
pub use identity::{validate_identifier, PoolId, RunId, ShardId, TenantId};
pub use interfaces::*;
pub use pool::{Lease, SelectionPolicy, WorkloadPool};
pub use run::{
    AttributionRecord, ChatMessage, ExecutionRun, InfrastructureEfficiencyMetrics,
    NormalizedResult, OutboxDispatchEntry, PoolRegistrationRequest, ResultManifest,
    RunEvent, RunStatus, RunSubmissionRequest, RunSubmissionResponse,
    ShardRegistrationRequest, UsageRecord,
};
pub use shard::{
    Capability, EncryptedCredential, FailureRecord, ModelEvidence, ProviderKind, Shard,
    ShardAvailability, MAX_SHARD_FAILURE_HISTORY,
};
pub use specifications::{
    FabricDomainEvent, ShardAdmissionSpecification, ShardCapabilitySpecification, Specification,
};

