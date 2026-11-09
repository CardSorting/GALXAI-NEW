// [LAYER: DOMAIN]
//! Domain-Driven Design (DDD) Specification Pattern (`ShardEligibilitySpecification`)
//! and Domain Events (`FabricDomainEvent`) for auditability and pure business policy evaluation.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::run::{RunStatus, UsageRecord};
use crate::domain::shard::{Capability, ProviderKind, Shard};

/// DDD Specification trait for composable business rules without infrastructure dependencies.
pub trait Specification<T> {
    fn is_satisfied_by(&self, candidate: &T) -> bool;
}

/// Evaluates whether a `Shard` satisfies capability & model requirements at a given instant.
#[derive(Debug, Clone)]
pub struct ShardCapabilitySpecification<'a> {
    pub model: &'a str,
    pub provider_filter: Option<ProviderKind>,
    pub required_capabilities: &'a [Capability],
    pub now: DateTime<Utc>,
}

impl<'a> Specification<Shard> for ShardCapabilitySpecification<'a> {
    fn is_satisfied_by(&self, shard: &Shard) -> bool {
        if let Some(pf) = self.provider_filter {
            if shard.provider != pf {
                return false;
            }
        }
        shard.supports(self.model, self.required_capabilities, self.now)
    }
}

/// Evaluates whether a capability-matched `Shard` is currently available and has capacity.
#[derive(Debug, Clone)]
pub struct ShardAdmissionSpecification {
    pub now: DateTime<Utc>,
    pub pool_cooldown_until: Option<DateTime<Utc>>,
}

impl Specification<Shard> for ShardAdmissionSpecification {
    fn is_satisfied_by(&self, shard: &Shard) -> bool {
        if let Some(cd) = self.pool_cooldown_until {
            if self.now < cd {
                return false;
            }
        }
        shard.is_available_at(self.now) && shard.has_capacity()
    }
}

/// Immutable Domain Events emitted during the execution lifecycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event_type", rename_all = "snake_case")]
pub enum FabricDomainEvent {
    ShardRegistered {
        tenant_id: String,
        shard_id: String,
        provider: ProviderKind,
        revision: u32,
        occurred_at: DateTime<Utc>,
    },
    ShardCredentialRotated {
        tenant_id: String,
        shard_id: String,
        new_revision: u32,
        occurred_at: DateTime<Utc>,
    },
    ShardRevoked {
        tenant_id: String,
        shard_id: String,
        occurred_at: DateTime<Utc>,
    },
    ShardEnteredCooldown {
        tenant_id: String,
        shard_id: String,
        cooldown_until: DateTime<Utc>,
        reason: String,
        occurred_at: DateTime<Utc>,
    },
    RunStatusTransitioned {
        tenant_id: String,
        run_id: String,
        from: RunStatus,
        to: RunStatus,
        occurred_at: DateTime<Utc>,
    },
    RunCompletedWithAttribution {
        tenant_id: String,
        run_id: String,
        pool_id: String,
        shard_id: String,
        provider: ProviderKind,
        model: String,
        usage: UsageRecord,
        occurred_at: DateTime<Utc>,
    },
}

