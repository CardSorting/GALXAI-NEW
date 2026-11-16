// [LAYER: INFRASTRUCTURE]
//! D1Ledger execution, quota, and usage operations.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::ledger_trait::{parse_pool_row, parse_run_row, parse_shard_row};
use crate::domain::types::{
    AttributionRecord, ExecutionRun, FabricError, FailureRecord, OutboxDispatchEntry, ProviderKind,
    RunStatus, Shard, ShardAvailability, UsageRecord,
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
            .get_mut(run_id)
            .filter(|r| {
                r.tenant_id == tenant_id && !r.status.can_transition_to(RunStatus::Dispatched)
            })
            .and_then(|r| r.idempotency_key.take());
        if let Some(key) = maybe_key {
            let entry_key = (tenant_id.to_string(), key);
            if guard.idempotency_index.get(&entry_key).map(|s| s.as_str()) == Some(run_id) {
                guard.idempotency_index.remove(&entry_key);
            }
            self.append_wal_locked(
                &LedgerWalEntry::InvalidateIdempotentRun {
                    run_id: run_id.to_string(),
                },
                &guard,
            );
        }
    }
}
