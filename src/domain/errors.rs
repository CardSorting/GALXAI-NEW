// [LAYER: DOMAIN]
//! Domain error taxonomy for the HEAV3NS Federated Inference Fabric.

use thiserror::Error;

use crate::domain::run::RunStatus;
use crate::domain::shard::{Capability, ProviderKind};
use crate::plumbing::crypto::CryptoError;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FabricError {
    #[error("unauthorized tenant access")]
    Unauthorized,
    #[error("forbidden: {0}")]
    Forbidden(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("internal error: {0}")]
    Internal(String),
    #[error("cross-tenant access denied: expected {expected}, got {actual}")]
    CrossTenantAccess { expected: String, actual: String },
    #[error(
        "cross-application access denied for tenant {tenant_id}: expected {expected_app}, got {actual_app}"
    )]
    CrossApplicationAccess {
        tenant_id: String,
        expected_app: String,
        actual_app: String,
    },
    #[error("{boundary} '{entity_id}' unavailable in state '{state}': {detail}")]
    BoundaryUnavailable {
        boundary: String,
        entity_id: String,
        state: String,
        detail: String,
    },
    #[error("encryption error: {0}")]
    EncryptionError(String),
    #[error("shard not found: {0}")]
    ShardNotFound(String),
    #[error("pool not found: {0}")]
    PoolNotFound(String),
    #[error("run not found: {0}")]
    RunNotFound(String),
    #[error(
        "unsupported model or capability: model={model}, required_capabilities={capabilities:?}"
    )]
    UnsupportedCapability {
        model: String,
        capabilities: Vec<Capability>,
    },
    #[error("no eligible shard available in pool {pool_id} (all shards in cooldown, revoked, or at capacity)")]
    NoAvailableCapacity { pool_id: String },
    #[error("invalid state transition from {from:?} to {to:?}")]
    InvalidStateTransition { from: RunStatus, to: RunStatus },
    #[error("duplicate execution claim for run {run_id}")]
    DuplicateExecutionClaim { run_id: String },
    #[error("provider error ({provider}): {message}")]
    ProviderError {
        provider: ProviderKind,
        message: String,
        rate_limited: bool,
        timeout: bool,
    },
    #[error("storage artifact not found: {0}")]
    ArtifactNotFound(String),
    #[error("quota exceeded ({scope}): {detail}")]
    QuotaExceeded { scope: String, detail: String },
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("gone: {0}")]
    Gone(String),
}

impl From<CryptoError> for FabricError {
    fn from(err: CryptoError) -> Self {
        match err {
            CryptoError::InvalidInput(msg) | CryptoError::CipherFailure(msg) => {
                FabricError::EncryptionError(msg)
            }
        }
    }
}
