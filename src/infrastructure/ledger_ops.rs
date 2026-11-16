// [LAYER: INFRASTRUCTURE]
//! D1Ledger execution, quota, and usage operations.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::ledger_trait::{parse_pool_row, parse_run_row, parse_shard_row};
use crate::domain::types::{
    AccountTierQuota, AttributionRecord, ExecutionRun, FabricError, FailureRecord,
    OutboxDispatchEntry, ProviderKind, RunStatus, Shard, ShardAvailability, ShardQuotaState,
    UsageRecord,
};
use crate::ledger::{D1Ledger, LedgerWalEntry, PersistedCredential};

impl D1Ledger {
    pub fn mark_outbox_dispatched(
        &self,
        tenant_id: &str,
        run_id: &str,
        entry_id: &str,
    ) -> Result<ExecutionRun, FabricError> {
        let mut guard = self.state.write();
        let entry_opt = guard
            .outbox
            .iter_mut()
            .find(|item| item.entry_id == entry_id);
        match entry_opt {
            Some(item) if !item.dispatched => {
                item.dispatched = true;
            }
            _ => {
                return Err(FabricError::DuplicateExecutionClaim {
                    run_id: run_id.to_string(),
                });
            }
        }
        let run = guard
            .runs
            .get_mut(run_id)
            .ok_or_else(|| FabricError::RunNotFound(run_id.to_string()))?;
        if run.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: run.tenant_id.clone(),
            });
        }
        if run.status == RunStatus::Reserved {
            run.status = RunStatus::Dispatched;
        }
        let updated_run = run.clone();
        self.append_wal_locked(
            &LedgerWalEntry::MarkOutboxDispatched {
                entry_id: entry_id.to_string(),
                run_id: run_id.to_string(),
                status: updated_run.status,
            },
            &guard,
        );
        Ok(updated_run)
    }

    pub fn pending_outbox_entries(&self) -> Vec<OutboxDispatchEntry> {
        let guard = self.state.read();
        guard
            .outbox
            .iter()
            .filter(|e| !e.dispatched)
            .cloned()
            .collect()
    }

    /// Atomic execution claim protecting against at-least-once duplicate queue delivery.
    pub fn claim_execution(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<(ExecutionRun, String), FabricError> {
        let mut guard = self.state.write();
        let run = guard
            .runs
            .get_mut(run_id)
            .ok_or_else(|| FabricError::RunNotFound(run_id.to_string()))?;
        if run.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: run.tenant_id.clone(),
            });
        }
        if run.attempt_id.is_some() || run.status != RunStatus::Dispatched {
            return Err(FabricError::DuplicateExecutionClaim {
                run_id: run_id.to_string(),
            });
        }
        let attempt_id = format!("att_{}", Uuid::new_v4().simple());
        run.attempt_id = Some(attempt_id.clone());
        run.status = RunStatus::Streaming;
        let updated = run.clone();
        self.append_wal_locked(
            &LedgerWalEntry::ClaimExecution {
                run_id: run_id.to_string(),
                attempt_id: attempt_id.clone(),
                status: updated.status,
            },
            &guard,
        );
        Ok((updated, attempt_id))
    }

    /// Adopts an attempt already claimed in Cloudflare D1 by a Worker queue consumer,
    /// or atomically claims an unclaimed `Dispatched` run.
    pub fn adopt_or_claim_execution(
        &self,
        tenant_id: &str,
        run_id: &str,
        preclaimed_attempt_id: Option<&str>,
    ) -> Result<(ExecutionRun, String), FabricError> {
        let Some(att) = preclaimed_attempt_id else {
            return self.claim_execution(tenant_id, run_id);
        };
        let mut guard = self.state.write();
        let run = guard
            .runs
            .get_mut(run_id)
            .ok_or_else(|| FabricError::RunNotFound(run_id.to_string()))?;
        if run.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: run.tenant_id.clone(),
            });
        }
        if run.attempt_id.as_deref() == Some(att) && run.status == RunStatus::Streaming {
            return Ok((run.clone(), att.to_string()));
        }
        if run.attempt_id.is_some() || run.status != RunStatus::Dispatched {
            return Err(FabricError::DuplicateExecutionClaim {
                run_id: run_id.to_string(),
            });
        }
        run.attempt_id = Some(att.to_string());
        run.status = RunStatus::Streaming;
        let updated = run.clone();
        self.append_wal_locked(
            &LedgerWalEntry::ClaimExecution {
                run_id: run_id.to_string(),
                attempt_id: att.to_string(),
                status: updated.status,
            },
            &guard,
        );
        Ok((updated, att.to_string()))
    }

    /// Settle terminal success outcome and record usage attribution atomically.
    pub fn commit_terminal_success(
        &self,
        tenant_id: &str,
        run_id: &str,
        manifest_key: String,
        usage: UsageRecord,
    ) -> Result<ExecutionRun, FabricError> {
        let mut guard = self.state.write();
        let run = guard
            .runs
            .get_mut(run_id)
            .ok_or_else(|| FabricError::RunNotFound(run_id.to_string()))?;
        if run.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: run.tenant_id.clone(),
            });
        }
        if run.status == RunStatus::Streaming || run.status == RunStatus::Dispatched {
            run.status = RunStatus::Finalizing;
        }
        if !run.status.can_transition_to(RunStatus::Succeeded)
            && run.status != RunStatus::Reconciling
        {
            return Err(FabricError::InvalidStateTransition {
                from: run.status,
                to: RunStatus::Succeeded,
            });
        }
        run.status = RunStatus::Succeeded;
        run.result_manifest_key = Some(manifest_key);
        run.usage = Some(usage.clone());
        run.completed_at = Some(Utc::now());

        let pool_id = run.pool_id.clone().unwrap_or_default();
        let shard_id = run.shard_id.clone().unwrap_or_default();
        let provider = run.provider.unwrap_or(ProviderKind::OpenAI);
        let model = run.model.clone();
        let updated_run = run.clone();

        let quota_shard_id = if shard_id.is_empty() {
            "joyride-cache".to_string()
        } else {
            shard_id.clone()
        };
        let total_tokens = usage.total_tokens as u64;

        let attribution = AttributionRecord {
            attribution_id: format!("attr_{}", Uuid::new_v4().simple()),
            tenant_id: tenant_id.to_string(),
            run_id: run_id.to_string(),
            pool_id,
            shard_id,
            provider,
            model,
            usage,
            recorded_at: Utc::now(),
        };
        guard.attributions.push(attribution.clone());
        self.append_wal_locked(
            &LedgerWalEntry::CommitTerminalSuccess {
                run: updated_run.clone(),
                attribution,
            },
            &guard,
        );
        drop(guard);

        self.record_inference_usage_quota(tenant_id, &quota_shard_id, total_tokens);

        Ok(updated_run)
    }

    /// Hydrates `shards`, `workload_pools`, and `tenant_tokens` from Cloudflare D1 on startup
    /// so a freshly started or scaled container has full control-plane state.
    pub async fn hydrate_startup_from_cloudflare(&self) -> Result<usize, FabricError> {
        let Some(ref d1) = self.cf_d1 else {
            return Ok(0);
        };
        let mut loaded_count = 0usize;

        if let Ok(rows) = d1
            .query(
                "SELECT shard_id, tenant_id, provider, max_concurrency, credential_revision, credential_nonce_hex, credential_ciphertext_hex, capabilities_json, provider_config_json, enabled, cooldown_until FROM shards",
                vec![],
            )
            .await
        {
            let mut guard = self.state.write();
            for row in rows {
                if let Some(shard) = parse_shard_row(&row) {
                    guard.shards.insert(shard.shard_id.clone(), shard);
                    loaded_count += 1;
                }
            }
        }

        if let Ok(rows) = d1
            .query(
                "SELECT pool_id, tenant_id, name, required_capabilities_json, supported_models_json, selection_policy, max_pool_concurrency, shard_ids_json FROM workload_pools",
                vec![],
            )
            .await
        {
            let mut guard = self.state.write();
            for row in rows {
                if let Some(pool) = parse_pool_row(&row) {
                    guard.pools.insert(pool.pool_id.clone(), pool);
                    loaded_count += 1;
                }
            }
        }

        Ok(loaded_count)
    }

    /// Hydrates a single run (plus its referenced shard and pool) from Cloudflare D1 if missing locally.
    pub async fn hydrate_run_context_from_cloudflare(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<(), FabricError> {
        let Some(ref d1) = self.cf_d1 else {
            return Ok(());
        };
        let needs_run = {
            let guard = self.state.read();
            !guard.runs.contains_key(run_id)
        };
        let mut target_shard_id: Option<String> = None;
        let mut target_pool_id: Option<String> = None;

        if needs_run {
            let rows = d1
                .query(
                    "SELECT run_id, tenant_id, idempotency_key, model, provider, pool_id, shard_id, lease_id, attempt_id, status, result_manifest_key, usage_json, error_message, created_at, completed_at FROM execution_runs WHERE run_id = ?1 AND tenant_id = ?2",
                    vec![serde_json::json!(run_id), serde_json::json!(tenant_id)],
                )
                .await?;
            if let Some(row) = rows.first() {
                if let Some(run) = parse_run_row(row) {
                    target_shard_id = run.shard_id.clone();
                    target_pool_id = run.pool_id.clone();
                    let mut guard = self.state.write();
                    if let Some(ref key) = run.idempotency_key {
                        guard
                            .idempotency_index
                            .insert((run.tenant_id.clone(), key.clone()), run.run_id.clone());
                    }
                    guard.runs.insert(run.run_id.clone(), run);
                }
            }
        } else {
            let guard = self.state.read();
            if let Some(run) = guard.runs.get(run_id) {
                target_shard_id = run.shard_id.clone();
                target_pool_id = run.pool_id.clone();
            }
        }

        if let Some(ref sid) = target_shard_id {
            let missing_shard = !self.state.read().shards.contains_key(sid);
            if missing_shard {
                let rows = d1
                    .query(
                        "SELECT shard_id, tenant_id, provider, max_concurrency, credential_revision, credential_nonce_hex, credential_ciphertext_hex, capabilities_json, provider_config_json, enabled, cooldown_until FROM shards WHERE shard_id = ?1 AND tenant_id = ?2",
                        vec![serde_json::json!(sid), serde_json::json!(tenant_id)],
                    )
                    .await?;
                if let Some(row) = rows.first() {
                    if let Some(shard) = parse_shard_row(row) {
                        self.state
                            .write()
                            .shards
                            .insert(shard.shard_id.clone(), shard);
                    }
                }
            }
        }

        if let Some(ref pid) = target_pool_id {
            let missing_pool = !self.state.read().pools.contains_key(pid);
            if missing_pool {
                let rows = d1
                    .query(
                        "SELECT pool_id, tenant_id, name, required_capabilities_json, supported_models_json, selection_policy, max_pool_concurrency, shard_ids_json FROM workload_pools WHERE pool_id = ?1 AND tenant_id = ?2",
                        vec![serde_json::json!(pid), serde_json::json!(tenant_id)],
                    )
                    .await?;
                if let Some(row) = rows.first() {
                    if let Some(pool) = parse_pool_row(row) {
                        self.state.write().pools.insert(pool.pool_id.clone(), pool);
                    }
                }
            }
        }

        Ok(())
    }

    pub fn get_run_for_tenant(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ExecutionRun, FabricError> {
        let guard = self.state.read();
        let run = guard
            .runs
            .get(run_id)
            .ok_or_else(|| FabricError::RunNotFound(run_id.to_string()))?;
        if run.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: run.tenant_id.clone(),
            });
        }
        Ok(run.clone())
    }

    pub fn list_runs_for_tenant(&self, tenant_id: &str) -> Vec<ExecutionRun> {
        let guard = self.state.read();
        let mut runs: Vec<ExecutionRun> = guard
            .runs
            .values()
            .filter(|r| r.tenant_id == tenant_id)
            .cloned()
            .collect();
        runs.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.run_id.cmp(&b.run_id))
        });
        runs
    }

    pub fn list_non_terminal_runs(&self) -> Vec<ExecutionRun> {
        let guard = self.state.read();
        guard
            .runs
            .values()
            .filter(|r| !r.status.is_terminal())
            .cloned()
            .collect()
    }

    /// Re-queues an interrupted run that had not yet been claimed by a runner (`attempt_id.is_none()`),
    /// ensuring `status` is `Dispatched`.
    pub fn ensure_dispatched_unclaimed(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<Option<ExecutionRun>, FabricError> {
        let mut guard = self.state.write();
        let run = guard
            .runs
            .get_mut(run_id)
            .ok_or_else(|| FabricError::RunNotFound(run_id.to_string()))?;
        if run.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: run.tenant_id.clone(),
            });
        }
        if run.attempt_id.is_none()
            && (run.status == RunStatus::Reserved || run.status == RunStatus::Dispatched)
        {
            run.status = RunStatus::Dispatched;
            let updated_run = run.clone();
            for entry in guard.outbox.iter_mut() {
                if entry.run_id == run_id && entry.tenant_id == tenant_id {
                    entry.dispatched = true;
                }
            }
            self.append_wal_locked(
                &LedgerWalEntry::EnsureDispatchedUnclaimed {
                    run_id: run_id.to_string(),
                },
                &guard,
            );
            return Ok(Some(updated_run));
        }
        Ok(None)
    }

    pub fn list_attributions_for_tenant(&self, tenant_id: &str) -> Vec<AttributionRecord> {
        let guard = self.state.read();
        guard
            .attributions
            .iter()
            .filter(|a| a.tenant_id == tenant_id)
            .cloned()
            .collect()
    }

    pub fn set_tenant_tier(&self, assignment: AccountTierQuota) -> AccountTierQuota {
        let mut guard = self.state.write();
        guard
            .tier_assignments
            .insert(assignment.tenant_id.clone(), assignment.clone());
        self.append_wal_locked(
            &LedgerWalEntry::SetTenantTier {
                assignment: assignment.clone(),
            },
            &guard,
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
            &guard,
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

        let already_exists = guard.shards.contains_key(shard_id);
        if !already_exists {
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

    pub fn check_tenant_inference_quota(&self, tenant_id: &str) -> Result<(), FabricError> {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let month_prefix = &today[..7];
        let guard = self.state.read();
        let policy = guard
            .tier_assignments
            .get(tenant_id)
            .cloned()
            .unwrap_or_else(|| AccountTierQuota::default_for_tenant(tenant_id))
            .effective_policy();
        let (runs_used, tokens_used) = guard
            .tenant_daily_usage
            .get(&(tenant_id.to_string(), today.clone()))
            .copied()
            .unwrap_or((0, 0));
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
            &guard,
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

    /// Atomically acquires a lease on the first candidate shard that still has capacity under
    /// `D1Ledger`'s write lock, preventing cross-pool TOCTOU lost updates on `Shard.active_leases`.
    pub fn acquire_shard_lease_atomic(
        &self,
        tenant_id: &str,
        candidate_shard_ids: &[String],
        lease_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<Shard>, FabricError> {
        let mut guard = self.state.write();
        let mut chosen_shard: Option<Shard> = None;
        for shard_id in candidate_shard_ids {
            let Some(shard) = guard.shards.get_mut(shard_id) else {
                continue;
            };
            if shard.tenant_id != tenant_id {
                continue;
            }
            if !shard.is_available_at(now) || !shard.has_capacity() {
                continue;
            }
            if shard.availability == ShardAvailability::Cooldown {
                shard.availability = ShardAvailability::Eligible;
                shard.cooldown_until = None;
            }
            shard.active_leases.insert(lease_id.to_string());
            chosen_shard = Some(shard.clone());
            break;
        }
        let Some(shard) = chosen_shard else {
            return Ok(None);
        };
        let cred = PersistedCredential {
            revision: shard.credential.revision,
            nonce_hex: shard.credential.nonce_hex.clone(),
            ciphertext_hex: shard.credential.ciphertext_hex.clone(),
        };
        self.append_wal_locked(
            &LedgerWalEntry::UpsertShard {
                shard: shard.clone(),
                cred,
            },
            &guard,
        );
        Ok(Some(shard))
    }

    /// Atomically releases a `lease_id` from the specified shard (or any tenant shard holding it
    /// after process restart when in-memory pool lease maps are empty).
    pub fn release_shard_lease(&self, tenant_id: &str, shard_id: Option<&str>, lease_id: &str) {
        let mut guard = self.state.write();
        let mut updated_shards: Vec<Shard> = Vec::new();
        if let Some(sid) = shard_id {
            if let Some(shard) = guard.shards.get_mut(sid) {
                if shard.tenant_id == tenant_id && shard.active_leases.remove(lease_id) {
                    updated_shards.push(shard.clone());
                }
            }
        } else {
            for shard in guard.shards.values_mut() {
                if shard.tenant_id == tenant_id && shard.active_leases.remove(lease_id) {
                    updated_shards.push(shard.clone());
                }
            }
        }
        for shard in updated_shards {
            let cred = PersistedCredential {
                revision: shard.credential.revision,
                nonce_hex: shard.credential.nonce_hex.clone(),
                ciphertext_hex: shard.credential.ciphertext_hex.clone(),
            };
            self.append_wal_locked(&LedgerWalEntry::UpsertShard { shard, cred }, &guard);
        }
    }

    /// Atomically appends a failure record and optional global cooldown without clobbering concurrent leases.
    pub fn record_shard_failure_atomic(
        &self,
        tenant_id: &str,
        shard_id: &str,
        failure: FailureRecord,
        cooldown_until: Option<DateTime<Utc>>,
    ) -> Result<Shard, FabricError> {
        let mut guard = self.state.write();
        let shard = guard
            .shards
            .get_mut(shard_id)
            .ok_or_else(|| FabricError::ShardNotFound(shard_id.to_string()))?;
        if shard.tenant_id != tenant_id {
            return Err(FabricError::CrossTenantAccess {
                expected: tenant_id.to_string(),
                actual: shard.tenant_id.clone(),
            });
        }
        shard.record_failure(failure);
        if let Some(until) = cooldown_until {
            shard.availability = ShardAvailability::Cooldown;
            shard.cooldown_until = Some(until);
        }
        let cloned = shard.clone();
        let cred = PersistedCredential {
            revision: cloned.credential.revision,
            nonce_hex: cloned.credential.nonce_hex.clone(),
            ciphertext_hex: cloned.credential.ciphertext_hex.clone(),
        };
        self.append_wal_locked(
            &LedgerWalEntry::UpsertShard {
                shard: cloned.clone(),
                cred,
            },
            &guard,
        );
        Ok(cloned)
    }

    /// Removes the `(tenant_id, idempotency_key)` index mapping for a pre-commitment rejected run
    /// so transient quota/capacity/validation retries do not stay pinned to a dead `Rejected` run.
    pub fn invalidate_idempotent_run(&self, tenant_id: &str, run_id: &str) {
        let mut guard = self.state.write();
        let maybe_key = guard
            .runs
            .get(run_id)
            .filter(|r| {
                r.tenant_id == tenant_id && !r.status.can_transition_to(RunStatus::Dispatched)
            })
            .and_then(|r| r.idempotency_key.clone());
        if let Some(key) = maybe_key {
            let entry_key = (tenant_id.to_string(), key);
            if guard.idempotency_index.get(&entry_key).map(|s| s.as_str()) == Some(run_id) {
                guard.idempotency_index.remove(&entry_key);
            }
        }
    }
}
