// [LAYER: CORE]
use chrono::{DateTime, Duration, Utc};
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

use crate::crypto::CredentialVault;
use crate::domain::{
    Capability, FabricError, FailureRecord, Lease, ModelEvidence, ProviderKind, SelectionPolicy,
    Shard, ShardAdmissionSpecification, ShardAvailability, ShardCapabilitySpecification,
    Specification, WorkloadPool,
};
use crate::ledger::D1Ledger;
use crate::plumbing::sync::SharedState;

/// Shard Registry: Registers, validates, encrypts, revokes, and discovers customer provider connections.
#[derive(Clone)]
pub struct ShardRegistry {
    ledger: D1Ledger,
    vault: CredentialVault,
    allow_loopback_endpoints: bool,
}

impl ShardRegistry {
    pub fn new(ledger: D1Ledger, vault: CredentialVault) -> Self {
        Self {
            ledger,
            vault,
            allow_loopback_endpoints: false,
        }
    }

    pub fn with_allow_loopback_endpoints(mut self, allow: bool) -> Self {
        self.allow_loopback_endpoints = allow;
        self
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_shard(
        &self,
        tenant_id: &str,
        shard_id: &str,
        provider: ProviderKind,
        plaintext_api_key: &str,
        max_concurrency: usize,
        evidence_list: Vec<ModelEvidence>,
        provider_config: HashMap<String, String>,
    ) -> Result<Shard, FabricError> {
        if let Some(ep) = provider_config
            .get("endpoint")
            .or_else(|| provider_config.get("base_url"))
            .map(String::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            crate::infrastructure::validate_provider_endpoint(ep, self.allow_loopback_endpoints)?;
        }
        self.ledger
            .check_shard_registration_quota(tenant_id, shard_id, max_concurrency.max(1))?;
        let existing = self.ledger.get_shard_for_tenant(tenant_id, shard_id).ok();
        let next_revision = existing
            .as_ref()
            .filter(|s| s.tenant_id == tenant_id)
            .map(|s| s.credential.revision + 1)
            .unwrap_or(1);
        let encrypted =
            self.vault
                .encrypt(tenant_id, shard_id, next_revision, plaintext_api_key)?;
        let mut model_evidence = HashMap::new();
        for ev in evidence_list {
            model_evidence.insert(ev.model_id.clone(), ev);
        }

        let now = Utc::now();
        let (availability, cooldown_until, active_leases, failure_history) = existing
            .filter(|s| s.tenant_id == tenant_id)
            .map(|s| {
                let active_cooldown = s.cooldown_until.filter(|until| *until > now);
                let avail = if active_cooldown.is_some() {
                    ShardAvailability::Cooldown
                } else {
                    ShardAvailability::Eligible
                };
                (avail, active_cooldown, s.active_leases, s.failure_history)
            })
            .unwrap_or((
                ShardAvailability::Eligible,
                None,
                BTreeSet::new(),
                Vec::new(),
            ));

        let shard = Shard {
            shard_id: shard_id.to_string(),
            tenant_id: tenant_id.to_string(),
            provider,
            credential: encrypted,
            model_evidence,
            availability,
            cooldown_until,
            max_concurrency: max_concurrency.max(1),
            active_leases,
            failure_history,
            provider_config,
        };

        self.ledger.upsert_shard(shard.clone())?;
        Ok(shard)
    }

    pub fn rotate_credential(
        &self,
        tenant_id: &str,
        shard_id: &str,
        new_plaintext_api_key: &str,
    ) -> Result<Shard, FabricError> {
        self.ledger
            .mutate_shard_for_tenant(tenant_id, shard_id, |shard| {
                let next_rev = shard.credential.revision + 1;
                shard.credential =
                    self.vault
                        .encrypt(tenant_id, shard_id, next_rev, new_plaintext_api_key)?;
                Ok(())
            })
    }

    pub fn update_model_evidence(
        &self,
        tenant_id: &str,
        shard_id: &str,
        evidence: ModelEvidence,
    ) -> Result<Shard, FabricError> {
        self.ledger
            .mutate_shard_for_tenant(tenant_id, shard_id, |shard| {
                shard
                    .model_evidence
                    .insert(evidence.model_id.clone(), evidence);
                Ok(())
            })
    }

    pub fn revoke_shard(&self, tenant_id: &str, shard_id: &str) -> Result<Shard, FabricError> {
        self.ledger
            .mutate_shard_for_tenant(tenant_id, shard_id, |shard| {
                shard.availability = ShardAvailability::Revoked;
                Ok(())
            })
    }

    pub fn decrypt_authorized_credential(
        &self,
        tenant_id: &str,
        shard_id: &str,
    ) -> Result<String, FabricError> {
        let shard = self.ledger.get_shard_for_tenant(tenant_id, shard_id)?;
        if shard.availability == ShardAvailability::Revoked {
            return Err(FabricError::Unauthorized);
        }
        self.vault.decrypt(tenant_id, shard_id, &shard.credential)
    }
}

#[derive(Debug, Default)]
struct PoolCoordState {
    active_pool_leases: HashMap<String, Lease>, // lease_id -> Lease
    rr_cursor: usize,
    pool_shard_cooldowns: HashMap<String, DateTime<Utc>>, // shard_id -> pool-specific cooldown_until
}

/// Durable Object Pool Coordinator keyed by `(tenant_id, pool_id)`.
/// Manages capability-aware shard selection, concurrent admission, leases, and cooldowns.
#[derive(Debug, Clone)]
pub struct PoolCoordinatorDO {
    pub tenant_id: String,
    pub pool_id: String,
    ledger: D1Ledger,
    state: SharedState<PoolCoordState>,
}

impl PoolCoordinatorDO {
    pub fn new(tenant_id: String, pool_id: String, ledger: D1Ledger) -> Self {
        Self {
            tenant_id,
            pool_id,
            ledger,
            state: SharedState::default(),
        }
    }

    pub fn acquire_lease(
        &self,
        tenant_id: &str,
        run_id: &str,
        model: &str,
        provider_filter: Option<ProviderKind>,
        required_caps: &[Capability],
    ) -> Result<(Lease, Shard), FabricError> {
        if tenant_id != self.tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: self.tenant_id.clone(),
                actual: tenant_id.to_string(),
            });
        }

        let pool = self.ledger.get_pool_for_tenant(tenant_id, &self.pool_id)?;
        let now = Utc::now();

        let mut coord = self.state.write();
        // Clean up expired pool-scoped shard cooldowns
        coord.pool_shard_cooldowns.retain(|_, until| now < *until);

        // Evaluate capability eligibility BEFORE pool concurrency so unsupported models/caps
        // always fail with 422 UnsupportedCapability even when the pool is saturated.
        let all_caps = pool.merged_required_capabilities(required_caps);
        let cap_spec = ShardCapabilitySpecification {
            model,
            provider_filter,
            required_capabilities: &all_caps,
            now,
        };

        // Distinguish capability eligibility from current capacity/cooldown
        let mut capability_matched_any = false;
        let mut eligible_shards: Vec<Shard> = Vec::new();

        for shard_id in &pool.shard_ids {
            let shard = self.ledger.get_shard_for_tenant(tenant_id, shard_id)?;
            if !cap_spec.is_satisfied_by(&shard) {
                continue;
            }
            capability_matched_any = true;

            let adm_spec = ShardAdmissionSpecification {
                now,
                pool_cooldown_until: coord.pool_shard_cooldowns.get(shard_id).copied(),
            };
            if !adm_spec.is_satisfied_by(&shard) {
                continue;
            }
            eligible_shards.push(shard);
        }

        if !capability_matched_any {
            return Err(FabricError::UnsupportedCapability {
                model: model.to_string(),
                capabilities: all_caps,
            });
        }

        if coord.active_pool_leases.len() >= pool.max_pool_concurrency || eligible_shards.is_empty()
        {
            return Err(FabricError::NoAvailableCapacity {
                pool_id: self.pool_id.clone(),
            });
        }

        let ordered_ids: Vec<String> = match &pool.policy {
            SelectionPolicy::LeastLoaded => {
                eligible_shards.sort_by_key(|s| (s.active_leases.len(), s.shard_id.clone()));
                eligible_shards.into_iter().map(|s| s.shard_id).collect()
            }
            SelectionPolicy::ProviderPreference(prefs) => {
                eligible_shards.sort_by_key(|s| {
                    let rank = prefs
                        .iter()
                        .position(|p| *p == s.provider)
                        .unwrap_or(usize::MAX);
                    (rank, s.active_leases.len(), s.shard_id.clone())
                });
                eligible_shards.into_iter().map(|s| s.shard_id).collect()
            }
            SelectionPolicy::RoundRobin => {
                let start = coord.rr_cursor % eligible_shards.len();
                coord.rr_cursor = coord.rr_cursor.wrapping_add(1);
                let mut rotated = Vec::with_capacity(eligible_shards.len());
                for i in 0..eligible_shards.len() {
                    let idx = (start + i) % eligible_shards.len();
                    rotated.push(eligible_shards[idx].shard_id.clone());
                }
                rotated
            }
        };

        let lease_id = format!("lease_{}", Uuid::new_v4().simple());
        let Some(updated_shard) =
            self.ledger
                .acquire_shard_lease_atomic(tenant_id, &ordered_ids, &lease_id, now)?
        else {
            return Err(FabricError::NoAvailableCapacity {
                pool_id: self.pool_id.clone(),
            });
        };

        let lease = Lease {
            lease_id: lease_id.clone(),
            run_id: run_id.to_string(),
            pool_id: self.pool_id.clone(),
            shard_id: updated_shard.shard_id.clone(),
            tenant_id: tenant_id.to_string(),
            acquired_at: now,
        };
        coord.active_pool_leases.insert(lease_id, lease.clone());

        Ok((lease, updated_shard))
    }

    pub fn release_lease(&self, tenant_id: &str, lease_id: &str) -> Result<(), FabricError> {
        if tenant_id != self.tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: self.tenant_id.clone(),
                actual: tenant_id.to_string(),
            });
        }
        let mut coord = self.state.write();
        let shard_id = coord
            .active_pool_leases
            .remove(lease_id)
            .map(|l| l.shard_id);
        drop(coord);
        self.ledger
            .release_shard_lease(tenant_id, shard_id.as_deref(), lease_id);
        Ok(())
    }

    pub fn report_shard_rate_limit(
        &self,
        tenant_id: &str,
        shard_id: &str,
        cooldown_secs: i64,
        reason: &str,
        pool_scoped_only: bool,
    ) -> Result<Shard, FabricError> {
        if tenant_id != self.tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: self.tenant_id.clone(),
                actual: tenant_id.to_string(),
            });
        }
        let until = Utc::now() + Duration::seconds(cooldown_secs.max(1));
        {
            let mut coord = self.state.write();
            coord
                .pool_shard_cooldowns
                .insert(shard_id.to_string(), until);
        }

        self.ledger.record_shard_failure_atomic(
            tenant_id,
            shard_id,
            FailureRecord {
                timestamp: Utc::now(),
                reason: reason.to_string(),
                was_rate_limit: true,
            },
            if pool_scoped_only { None } else { Some(until) },
        )
    }

    pub fn active_lease_count(&self) -> usize {
        self.state.read().active_pool_leases.len()
    }

    /// Sweeps and releases leases older than `max_age_secs` (recovering capacity if a runner crashed).
    pub fn sweep_expired_leases(&self, max_age_secs: i64) -> usize {
        let cutoff = Utc::now() - Duration::seconds(max_age_secs.max(0));
        let mut coord = self.state.write();
        let expired_ids: Vec<String> = coord
            .active_pool_leases
            .iter()
            .filter(|(_, lease)| lease.acquired_at <= cutoff)
            .map(|(id, _)| id.clone())
            .collect();

        let count = expired_ids.len();
        let mut expired = Vec::with_capacity(count);
        for lease_id in expired_ids {
            if let Some(lease) = coord.active_pool_leases.remove(&lease_id) {
                expired.push((lease_id, lease.shard_id));
            }
        }
        let now = Utc::now();
        coord.pool_shard_cooldowns.retain(|_, until| now < *until);
        drop(coord);
        for (lease_id, shard_id) in expired {
            self.ledger
                .release_shard_lease(&self.tenant_id, Some(&shard_id), &lease_id);
        }
        count
    }
}

/// Federation Router & Directory: Resolves tenant workloads to the appropriate pool and
/// coordinates across independent PoolCoordinatorDO instances.
#[derive(Clone)]
pub struct FederationRouter {
    ledger: D1Ledger,
    coordinators: SharedState<HashMap<(String, String), PoolCoordinatorDO>>,
}

impl FederationRouter {
    pub fn new(ledger: D1Ledger) -> Self {
        Self {
            ledger,
            coordinators: SharedState::default(),
        }
    }

    pub fn register_pool(&self, pool: WorkloadPool) -> Result<PoolCoordinatorDO, FabricError> {
        let tenant_id = pool.tenant_id.clone();
        let pool_id = pool.pool_id.clone();
        self.ledger.upsert_pool(pool)?;
        Ok(self.get_or_create_coordinator(&tenant_id, &pool_id))
    }

    pub fn get_or_create_coordinator(&self, tenant_id: &str, pool_id: &str) -> PoolCoordinatorDO {
        let key = (tenant_id.to_string(), pool_id.to_string());
        if let Some(existing) = self.coordinators.read().get(&key) {
            return existing.clone();
        }
        let mut guard = self.coordinators.write();
        guard
            .entry(key)
            .or_insert_with(|| {
                PoolCoordinatorDO::new(
                    tenant_id.to_string(),
                    pool_id.to_string(),
                    self.ledger.clone(),
                )
            })
            .clone()
    }

    /// Resolves which pool(s) owned by `tenant_id` can satisfy `model`, `provider_filter`, and `required_caps`,
    /// then asks the matching PoolCoordinatorDO to reserve an eligible shard.
    pub fn route_and_reserve(
        &self,
        tenant_id: &str,
        run_id: &str,
        explicit_pool_id: Option<&str>,
        model: &str,
        provider_filter: Option<ProviderKind>,
        required_caps: &[Capability],
    ) -> Result<(WorkloadPool, Lease, Shard), FabricError> {
        if let Some(pool_id) = explicit_pool_id {
            let pool = self.ledger.get_pool_for_tenant(tenant_id, pool_id)?;
            if !pool.supported_models.is_empty() && !pool.supported_models.contains(model) {
                return Err(FabricError::UnsupportedCapability {
                    model: model.to_string(),
                    capabilities: required_caps.to_vec(),
                });
            }
            let coord = self.get_or_create_coordinator(tenant_id, pool_id);
            let (lease, shard) =
                coord.acquire_lease(tenant_id, run_id, model, provider_filter, required_caps)?;
            return Ok((pool, lease, shard));
        }

        let mut candidate_pools = self.ledger.list_pools_for_tenant(tenant_id);
        // Deterministic ordering: pools whose required_capabilities best match `required_caps` first, then by pool_id
        candidate_pools.sort_by_key(|p| {
            let overlap = required_caps
                .iter()
                .filter(|c| p.required_capabilities.contains(c))
                .count();
            (std::cmp::Reverse(overlap), p.pool_id.clone())
        });

        let mut saw_capability_match = false;
        let mut last_capacity_pool_id = None;

        for pool in candidate_pools {
            if !pool.supported_models.is_empty() && !pool.supported_models.contains(model) {
                continue;
            }
            if !required_caps.iter().all(|c| {
                pool.required_capabilities.contains(c) || pool.required_capabilities.is_empty()
            }) {
                // Still check if shards inside the pool support the requested capabilities
            }
            let coord = self.get_or_create_coordinator(tenant_id, &pool.pool_id);
            match coord.acquire_lease(tenant_id, run_id, model, provider_filter, required_caps) {
                Ok((lease, shard)) => return Ok((pool, lease, shard)),
                Err(FabricError::NoAvailableCapacity { pool_id }) => {
                    saw_capability_match = true;
                    last_capacity_pool_id = Some(pool_id);
                }
                Err(FabricError::UnsupportedCapability { .. }) => {
                    continue;
                }
                Err(e) => return Err(e),
            }
        }

        if saw_capability_match {
            Err(FabricError::NoAvailableCapacity {
                pool_id: last_capacity_pool_id.unwrap_or_else(|| "federated".to_string()),
            })
        } else {
            Err(FabricError::UnsupportedCapability {
                model: model.to_string(),
                capabilities: required_caps.to_vec(),
            })
        }
    }

    /// Validates tenant pool ownership, active non-revoked capability support, and shard/runtime quotas
    /// before serving a JoyRide cache hit without reserving a capacity lease.
    pub fn verify_cache_hit_admission(
        &self,
        tenant_id: &str,
        explicit_pool_id: Option<&str>,
        model: &str,
        provider_filter: Option<ProviderKind>,
        required_caps: &[Capability],
    ) -> Result<(), FabricError> {
        let candidate_pools = if let Some(pool_id) = explicit_pool_id {
            let pool = self.ledger.get_pool_for_tenant(tenant_id, pool_id)?;
            if !pool.supported_models.is_empty() && !pool.supported_models.contains(model) {
                return Err(FabricError::UnsupportedCapability {
                    model: model.to_string(),
                    capabilities: required_caps.to_vec(),
                });
            }
            vec![pool]
        } else {
            self.ledger
                .list_pools_for_tenant(tenant_id)
                .into_iter()
                .filter(|p| p.supported_models.is_empty() || p.supported_models.contains(model))
                .collect()
        };

        let now = Utc::now();
        let mut last_policy_err: Option<FabricError> = None;
        for pool in candidate_pools {
            for shard_id in &pool.shard_ids {
                let Ok(shard) = self.ledger.get_shard_for_tenant(tenant_id, shard_id) else {
                    continue;
                };
                if shard.availability == ShardAvailability::Revoked {
                    continue;
                }
                if provider_filter.is_some_and(|p| shard.provider != p) {
                    continue;
                }
                if !shard.supports(model, required_caps, now) {
                    continue;
                }
                if shard.provider_config.get("runtime").map(|s| s.trim()) == Some("agent") {
                    if let Err(e) = self.ledger.check_agent_runtime_allowed(tenant_id) {
                        last_policy_err = Some(e);
                        continue;
                    }
                }
                if let Err(e) = self
                    .ledger
                    .check_shard_inference_quota(tenant_id, &shard.shard_id)
                {
                    last_policy_err = Some(e);
                    continue;
                }
                return Ok(());
            }
        }
        Err(
            last_policy_err.unwrap_or_else(|| FabricError::UnsupportedCapability {
                model: model.to_string(),
                capabilities: required_caps.to_vec(),
            }),
        )
    }

    pub fn sweep_all_expired_leases(&self, max_age_secs: i64) -> usize {
        let coords: Vec<PoolCoordinatorDO> = self.coordinators.read().values().cloned().collect();
        coords
            .into_iter()
            .map(|c| c.sweep_expired_leases(max_age_secs))
            .sum()
    }
}
