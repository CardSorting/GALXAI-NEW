// [LAYER: INFRASTRUCTURE]
//! Account tier quotas, per-shard quotas, and runtime/inference quota accounting for `D1Ledger`.

use chrono::Utc;

use crate::domain::types::{AccountTierQuota, FabricError, ShardAvailability, ShardQuotaState};
use crate::ledger::{D1Ledger, LedgerWalEntry};

impl D1Ledger {
    pub fn set_tenant_tier(&self, assignment: AccountTierQuota) -> AccountTierQuota {
        let mut guard = self.state.write();
        guard
            .tier_assignments
            .insert(assignment.tenant_id.clone(), assignment.clone());
        self.append_wal_locked(
            &LedgerWalEntry::SetTenantTier {
                assignment: assignment.clone(),
            },
            &mut guard,
        );
        assignment
    }

    pub fn get_tenant_tier(&self, tenant_id: &str) -> AccountTierQuota {
        self.state
            .read()
            .tier_assignments
            .get(tenant_id)
            .cloned()
            .unwrap_or_else(|| AccountTierQuota::default_for_tenant(tenant_id))
    }

    pub fn set_shard_quota(
        &self,
        tenant_id: &str,
        shard_id: &str,
        daily_run_limit: Option<u64>,
        daily_token_limit: Option<u64>,
    ) -> Result<ShardQuotaState, FabricError> {
        let _ = self.get_shard_for_tenant(tenant_id, shard_id)?;
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let mut guard = self.state.write();
        let entry = guard
            .shard_quotas
            .entry((tenant_id.to_string(), shard_id.to_string()))
            .or_insert_with(|| ShardQuotaState {
                tenant_id: tenant_id.to_string(),
                shard_id: shard_id.to_string(),
                window_date: today.clone(),
                daily_run_limit: None,
                daily_token_limit: None,
                runs_used: 0,
                tokens_used: 0,
            });
        if entry.window_date != today {
            entry.window_date = today;
            entry.runs_used = 0;
            entry.tokens_used = 0;
        }
        entry.daily_run_limit = daily_run_limit;
        entry.daily_token_limit = daily_token_limit;
        let updated = entry.clone();
        self.append_wal_locked(
            &LedgerWalEntry::SetShardQuota {
                quota: updated.clone(),
            },
            &mut guard,
        );
        Ok(updated)
    }

    pub fn check_shard_registration_quota(
        &self,
        tenant_id: &str,
        shard_id: &str,
        max_concurrency: usize,
    ) -> Result<(), FabricError> {
        let guard = self.state.read();
        let policy = guard
            .tier_assignments
            .get(tenant_id)
            .cloned()
            .unwrap_or_else(|| AccountTierQuota::default_for_tenant(tenant_id))
            .effective_policy();

        if max_concurrency > policy.max_concurrency_per_shard {
            return Err(FabricError::QuotaExceeded {
                scope: "shard_concurrency".to_string(),
                detail: format!(
                    "requested max_concurrency {max_concurrency} exceeds {} tier limit {}",
                    policy.tier.as_str(),
                    policy.max_concurrency_per_shard
                ),
            });
        }

        let already_active = if let Some(existing) = guard.shards.get(shard_id) {
            if existing.tenant_id != tenant_id {
                return Err(FabricError::CrossTenantAccess {
                    expected: tenant_id.to_string(),
                    actual: existing.tenant_id.clone(),
                });
            }
            !matches!(existing.availability, ShardAvailability::Revoked)
        } else {
            false
        };
        if !already_active {
            let active_count = guard
                .shards
                .values()
                .filter(|s| {
                    s.tenant_id == tenant_id
                        && !matches!(s.availability, ShardAvailability::Revoked)
                })
                .count();
            if active_count >= policy.max_shards {
                return Err(FabricError::QuotaExceeded {
                    scope: "account_tier_shards".to_string(),
                    detail: format!(
                        "tenant '{tenant_id}' has {active_count}/{} active shards on {} tier",
                        policy.max_shards,
                        policy.tier.as_str()
                    ),
                });
            }
        }
        Ok(())
    }

    fn effective_daily_runs_used(
        guard: &crate::ledger::LedgerState,
        tenant_id: &str,
        today: &str,
    ) -> (u64, u64) {
        let (runs_used, tokens_used) = guard
            .tenant_daily_usage
            .get(&(tenant_id.to_string(), today.to_string()))
            .copied()
            .unwrap_or((0, 0));
        let reserved = guard
            .inflight_quota_runs
            .get(&(tenant_id.to_string(), today.to_string()))
            .map_or(0u64, |s| s.len() as u64);
        (runs_used.saturating_add(reserved), tokens_used)
    }

    pub fn check_tenant_inference_quota(&self, tenant_id: &str) -> Result<(), FabricError> {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let guard = self.state.read();
        Self::verify_tenant_quota_locked(&guard, tenant_id, &today)
    }

    pub fn check_and_reserve_tenant_inference_quota(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<(), FabricError> {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let mut guard = self.state.write();
        Self::verify_tenant_quota_locked(&guard, tenant_id, &today)?;
        guard
            .inflight_quota_runs
            .entry((tenant_id.to_string(), today))
            .or_default()
            .insert(run_id.to_string());
        Ok(())
    }

    fn verify_tenant_quota_locked(
        guard: &crate::ledger::LedgerState,
        tenant_id: &str,
        today: &str,
    ) -> Result<(), FabricError> {
        let month_prefix = &today[..7];
        let policy = guard
            .tier_assignments
            .get(tenant_id)
            .cloned()
            .unwrap_or_else(|| AccountTierQuota::default_for_tenant(tenant_id))
            .effective_policy();
        let (runs_used, tokens_used) = Self::effective_daily_runs_used(guard, tenant_id, today);
        let monthly_tokens_used: u64 = guard
            .tenant_daily_usage
            .iter()
            .filter(|((tid, date), _)| tid == tenant_id && date.starts_with(month_prefix))
            .map(|(_, (_, tok))| *tok)
            .fold(0u64, |acc, t| acc.saturating_add(t));

        if runs_used >= policy.daily_run_limit {
            return Err(FabricError::QuotaExceeded {
                scope: "account_daily_runs".to_string(),
                detail: format!(
                    "daily run quota exhausted ({runs_used}/{}) on {} tier",
                    policy.daily_run_limit,
                    policy.tier.as_str()
                ),
            });
        }
        if tokens_used >= policy.daily_token_limit {
            return Err(FabricError::QuotaExceeded {
                scope: "account_daily_tokens".to_string(),
                detail: format!(
                    "daily token quota exhausted ({tokens_used}/{}) on {} tier",
                    policy.daily_token_limit,
                    policy.tier.as_str()
                ),
            });
        }
        if monthly_tokens_used >= policy.monthly_token_limit {
            return Err(FabricError::QuotaExceeded {
                scope: "account_monthly_tokens".to_string(),
                detail: format!(
                    "monthly token quota exhausted ({monthly_tokens_used}/{}) on {} tier",
                    policy.monthly_token_limit,
                    policy.tier.as_str()
                ),
            });
        }
        Ok(())
    }

    pub fn check_agent_runtime_allowed(&self, tenant_id: &str) -> Result<(), FabricError> {
        let guard = self.state.read();
        let policy = guard
            .tier_assignments
            .get(tenant_id)
            .cloned()
            .unwrap_or_else(|| AccountTierQuota::default_for_tenant(tenant_id))
            .effective_policy();
        if !policy.allow_agent_runtime {
            return Err(FabricError::QuotaExceeded {
                scope: "agent_runtime".to_string(),
                detail: format!(
                    "agent runtime is not enabled on {} tier",
                    policy.tier.as_str()
                ),
            });
        }
        Ok(())
    }

    pub fn check_shard_inference_quota(
        &self,
        tenant_id: &str,
        shard_id: &str,
    ) -> Result<(), FabricError> {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let guard = self.state.read();
        if let Some(sq) = guard
            .shard_quotas
            .get(&(tenant_id.to_string(), shard_id.to_string()))
        {
            if sq.window_date == today {
                if let Some(limit) = sq.daily_run_limit {
                    if sq.runs_used >= limit {
                        return Err(FabricError::QuotaExceeded {
                            scope: "shard_daily_runs".to_string(),
                            detail: format!(
                                "shard '{shard_id}' daily run quota exhausted ({}/{limit})",
                                sq.runs_used
                            ),
                        });
                    }
                }
                if let Some(limit) = sq.daily_token_limit {
                    if sq.tokens_used >= limit {
                        return Err(FabricError::QuotaExceeded {
                            scope: "shard_daily_tokens".to_string(),
                            detail: format!(
                                "shard '{shard_id}' daily token quota exhausted ({}/{limit})",
                                sq.tokens_used
                            ),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn record_inference_usage_quota(&self, tenant_id: &str, shard_id: &str, tokens: u64) {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let mut guard = self.state.write();
        let entry = guard
            .tenant_daily_usage
            .entry((tenant_id.to_string(), today.clone()))
            .or_insert((0, 0));
        entry.0 = entry.0.saturating_add(1);
        entry.1 = entry.1.saturating_add(tokens);

        if !shard_id.is_empty() {
            let sq = guard
                .shard_quotas
                .entry((tenant_id.to_string(), shard_id.to_string()))
                .or_insert_with(|| ShardQuotaState {
                    tenant_id: tenant_id.to_string(),
                    shard_id: shard_id.to_string(),
                    window_date: today.clone(),
                    daily_run_limit: None,
                    daily_token_limit: None,
                    runs_used: 0,
                    tokens_used: 0,
                });
            if sq.window_date != today {
                sq.window_date = today.clone();
                sq.runs_used = 0;
                sq.tokens_used = 0;
            }
            sq.runs_used = sq.runs_used.saturating_add(1);
            sq.tokens_used = sq.tokens_used.saturating_add(tokens);
        }

        self.append_wal_locked(
            &LedgerWalEntry::RecordQuotaUsage {
                tenant_id: tenant_id.to_string(),
                shard_id: shard_id.to_string(),
                window_date: today,
                runs_delta: 1,
                tokens_delta: tokens,
            },
            &mut guard,
        );
    }

    pub fn get_quota_summary(&self, tenant_id: &str) -> serde_json::Value {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let guard = self.state.read();
        let assignment = guard
            .tier_assignments
            .get(tenant_id)
            .cloned()
            .unwrap_or_else(|| AccountTierQuota::default_for_tenant(tenant_id));
        let policy = assignment.effective_policy();
        let (runs_used, tokens_used) = guard
            .tenant_daily_usage
            .get(&(tenant_id.to_string(), today.clone()))
            .copied()
            .unwrap_or((0, 0));
        let active_shards = guard
            .shards
            .values()
            .filter(|s| {
                s.tenant_id == tenant_id && !matches!(s.availability, ShardAvailability::Revoked)
            })
            .count();
        let shard_quotas: Vec<ShardQuotaState> = guard
            .shard_quotas
            .values()
            .filter(|sq| sq.tenant_id == tenant_id)
            .cloned()
            .collect();
        serde_json::json!({
            "tenant_id": tenant_id,
            "tier": policy.tier,
            "policy": policy,
            "window_date": today,
            "usage": {
                "active_shards": active_shards,
                "runs_used": runs_used,
                "tokens_used": tokens_used,
            },
            "shard_quotas": shard_quotas,
        })
    }
}
