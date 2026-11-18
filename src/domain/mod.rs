// [LAYER: DOMAIN]
//! Domain Layer Barrel — Pure DDD Aggregates, Entities, Value Objects, Specifications, Domain Events,
//! formal Contractual Sovereignty interfaces (`I*`), and pure type models.
//!
//! Zero dependencies on Core, Infrastructure, or UI.

pub mod auth;
pub mod causal_trace;
pub mod cms;
pub mod commission12;
pub mod composition;
pub mod errors;
pub mod identity;
pub mod interfaces;
pub mod isolation;
pub mod mechanism_attribution;
pub mod pool;
pub mod predictive;
pub mod production_infrastructure;
pub mod quota;
pub mod run;
pub mod shard;
pub mod simulation;
pub mod specifications;
pub mod types;

pub use auth::*;
pub use cms::*;
pub use errors::FabricError;
pub use identity::{
    validate_identifier, ApplicationId, PoolId, RunId, ShardId, TenantApplicationId, TenantId,
};
pub use interfaces::*;
pub use isolation::*;
pub use mechanism_attribution::*;
pub use pool::{Lease, SelectionPolicy, WorkloadPool};
pub use predictive::*;
pub use quota::{AccountTierQuota, InferenceTierKind, InferenceTierPolicy, ShardQuotaState};
pub use run::{
    AttributionRecord, ChatMessage, ExecutionRun, InfrastructureEfficiencyMetrics,
    NormalizedResult, OutboxDispatchEntry, PoolRegistrationRequest, ResultManifest, RunEvent,
    RunStatus, RunSubmissionRequest, RunSubmissionResponse, ShardRegistrationRequest, UsageRecord,
};
pub use shard::{
    Capability, EncryptedCredential, FailureRecord, ModelEvidence, ProviderKind, Shard,
    ShardAvailability, MAX_SHARD_FAILURE_HISTORY,
};
pub use simulation::*;
pub use specifications::{
    FabricDomainEvent, ShardAdmissionSpecification, ShardCapabilitySpecification, Specification,
};
