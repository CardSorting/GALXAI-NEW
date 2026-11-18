// [LAYER: DOMAIN]
//! Pure Domain-Driven Design (DDD) Value Objects (`TenantId`, `ShardId`, `PoolId`, `RunId`, `LeaseId`)
//! enforcing identifier invariants (non-empty, bounded length, path-traversal safe).

use serde::{Deserialize, Serialize};

use crate::domain::errors::FabricError;

/// Validates that an identifier is non-empty, <= 128 chars, and free of path traversal or control chars.
pub fn validate_identifier(kind: &str, raw: &str) -> Result<String, FabricError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(FabricError::BadRequest(format!("{kind} must not be empty")));
    }
    if trimmed.len() > 128 {
        return Err(FabricError::BadRequest(format!(
            "{kind} exceeds maximum length of 128 characters"
        )));
    }
    if trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.chars().any(|c| c.is_control())
    {
        return Err(FabricError::BadRequest(format!(
            "{kind} contains invalid path or control characters"
        )));
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TenantId(String);

impl TenantId {
    pub fn parse(raw: &str) -> Result<Self, FabricError> {
        Ok(Self(validate_identifier("tenant_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for TenantId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ShardId(String);

impl ShardId {
    pub fn parse(raw: &str) -> Result<Self, FabricError> {
        Ok(Self(validate_identifier("shard_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ShardId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PoolId(String);

impl PoolId {
    pub fn parse(raw: &str) -> Result<Self, FabricError> {
        Ok(Self(validate_identifier("pool_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for PoolId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(String);

impl RunId {
    pub fn parse(raw: &str) -> Result<Self, FabricError> {
        Ok(Self(validate_identifier("run_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for RunId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ApplicationId(String);

impl ApplicationId {
    pub fn parse(raw: &str) -> Result<Self, FabricError> {
        Ok(Self(validate_identifier("application_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ApplicationId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TenantApplicationId(String);

impl TenantApplicationId {
    pub fn parse(raw: &str) -> Result<Self, FabricError> {
        Ok(Self(validate_identifier("tenant_application_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for TenantApplicationId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
