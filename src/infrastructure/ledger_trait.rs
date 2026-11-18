// [LAYER: INFRASTRUCTURE]
//! ID1Ledger trait implementation for D1Ledger.

use chrono::{DateTime, Utc};
use std::collections::HashMap;

use crate::domain::interfaces::ID1Ledger;
use crate::domain::types::{
    Capability, EncryptedCredential, ExecutionRun, FabricError, ModelEvidence, ProviderKind,
    RunStatus, SelectionPolicy, Shard, ShardAvailability, UsageRecord, WorkloadPool,
};
use crate::ledger::{D1Ledger, LedgerWalEntry};
use crate::plumbing::crypto::sha256_hex;

impl ID1Ledger for D1Ledger {
    fn register_tenant_token(&self, tenant_id: &str, token: &str) {
        D1Ledger::register_tenant_token(self, tenant_id, token);
    }

    fn authenticate_token(&self, token: &str) -> Result<String, FabricError> {
        D1Ledger::authenticate_token(self, token)
    }

    fn upsert_shard(&self, shard: Shard) -> Result<(), FabricError> {
        D1Ledger::upsert_shard(self, shard)
    }

    fn get_shard_for_tenant(&self, tenant_id: &str, shard_id: &str) -> Result<Shard, FabricError> {
        D1Ledger::get_shard_for_tenant(self, tenant_id, shard_id)
    }

    fn list_shards_for_tenant(&self, tenant_id: &str) -> Vec<Shard> {
        D1Ledger::list_shards_for_tenant(self, tenant_id)
    }

    fn upsert_pool(&self, pool: WorkloadPool) -> Result<(), FabricError> {
        D1Ledger::upsert_pool(self, pool)
    }

    fn get_pool_for_tenant(
        &self,
        tenant_id: &str,
        pool_id: &str,
    ) -> Result<WorkloadPool, FabricError> {
        D1Ledger::get_pool_for_tenant(self, tenant_id, pool_id)
    }

    fn list_pools_for_tenant(&self, tenant_id: &str) -> Vec<WorkloadPool> {
        D1Ledger::list_pools_for_tenant(self, tenant_id)
    }

    fn get_run_for_tenant(
        &self,
        tenant_id: &str,
        run_id: &str,
    ) -> Result<ExecutionRun, FabricError> {
        D1Ledger::get_run_for_tenant(self, tenant_id, run_id)
    }

    fn list_runs_for_tenant(&self, tenant_id: &str) -> Vec<ExecutionRun> {
        D1Ledger::list_runs_for_tenant(self, tenant_id)
    }
}

pub(crate) fn wal_entry_to_d1_sql(entry: &LedgerWalEntry) -> Vec<(String, Vec<serde_json::Value>)> {
    use serde_json::json;
    match entry {
        LedgerWalEntry::RegisterTenantToken { tenant_id, token } => {
            let hash = token
                .strip_prefix("sha256:")
                .map(ToString::to_string)
                .unwrap_or_else(|| sha256_hex(token.as_bytes()));
            vec![(
                "INSERT OR REPLACE INTO tenant_tokens (token_hash, tenant_id) VALUES (?1, ?2)"
                    .to_string(),
                vec![json!(hash), json!(tenant_id)],
            )]
        }
        LedgerWalEntry::UpsertShard { shard, cred } => {
            let caps =
                serde_json::to_string(&shard.model_evidence).unwrap_or_else(|_| "{}".to_string());
            let cfg_json =
                serde_json::to_string(&shard.provider_config).unwrap_or_else(|_| "{}".to_string());
            let cooldown = shard.cooldown_until.map(|t| t.to_rfc3339());
            let enabled = !matches!(
                shard.availability,
                crate::domain::types::ShardAvailability::Revoked
            );
            vec![(
                "INSERT OR REPLACE INTO shards (shard_id, tenant_id, provider, max_concurrency, credential_revision, credential_nonce_hex, credential_ciphertext_hex, capabilities_json, provider_config_json, enabled, cooldown_until) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)".to_string(),
                vec![
                    json!(shard.shard_id),
                    json!(shard.tenant_id),
                    json!(shard.provider),
                    json!(shard.max_concurrency),
                    json!(cred.revision),
                    json!(cred.nonce_hex),
                    json!(cred.ciphertext_hex),
                    json!(caps),
                    json!(cfg_json),
                    json!(if enabled { 1 } else { 0 }),
                    json!(cooldown),
                ],
            )]
        }
        LedgerWalEntry::UpsertPool { pool } => {
            let shard_ids = serde_json::to_string(&pool.shard_ids).unwrap_or_else(|_| "[]".to_string());
            let req_caps = serde_json::to_string(&pool.required_capabilities)
                .unwrap_or_else(|_| "[]".to_string());
            let models =
                serde_json::to_string(&pool.supported_models).unwrap_or_else(|_| "[]".to_string());
            vec![(
                "INSERT OR REPLACE INTO workload_pools (pool_id, tenant_id, name, required_capabilities_json, supported_models_json, selection_policy, max_pool_concurrency, shard_ids_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)".to_string(),
                vec![
                    json!(pool.pool_id),
                    json!(pool.tenant_id),
                    json!(pool.name),
                    json!(req_caps),
                    json!(models),
                    json!(serde_json::to_string(&pool.policy).unwrap_or_else(|_| "\"LeastLoaded\"".to_string())),
                    json!(pool.max_pool_concurrency),
                    json!(shard_ids),
                ],
            )]
        }
        LedgerWalEntry::CreateRun { run } => {
            let req_caps = serde_json::to_string(&run.required_capabilities)
                .unwrap_or_else(|_| "[]".to_string());
            vec![
                (
                    "INSERT OR IGNORE INTO execution_runs (run_id, tenant_id, idempotency_key, model, provider, pool_id, shard_id, lease_id, attempt_id, status, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)".to_string(),
                    vec![
                        json!(run.run_id),
                        json!(run.tenant_id),
                        json!(run.idempotency_key),
                        json!(run.model),
                        json!(run.provider),
                        json!(run.pool_id),
                        json!(run.shard_id),
                        json!(run.lease_id),
                        json!(run.attempt_id),
                        json!(run.status),
                        json!(run.created_at.to_rfc3339()),
                    ],
                ),
                (
                    "UPDATE execution_runs SET requested_provider = ?2, required_capabilities_json = ?3, requested_pool_id = ?4, application_id = ?5, tenant_application_id = ?6, installation_epoch = ?7 WHERE run_id = ?1 AND tenant_id = ?8".to_string(),
                    vec![
                        json!(run.run_id),
                        json!(run.requested_provider),
                        json!(req_caps),
                        json!(run.requested_pool_id),
                        json!(run.application_id),
                        json!(run.tenant_application_id),
                        json!(run.installation_epoch),
                        json!(run.tenant_id),
                    ],
                ),
            ]
        }
        LedgerWalEntry::TransitionRunStatus {
            run_id,
            tenant_id,
            status,
            error_message,
            completed_at,
        } => vec![(
            "UPDATE execution_runs SET status = ?1, error_message = ?2, completed_at = ?3 WHERE run_id = ?4 AND (?5 = '' OR tenant_id = ?5)".to_string(),
            vec![
                json!(status),
                json!(error_message),
                json!(completed_at.map(|t| t.to_rfc3339())),
                json!(run_id),
                json!(tenant_id),
            ],
        )],
        LedgerWalEntry::CommitReservationAndOutbox { run, outbox } => vec![
            (
                "UPDATE execution_runs SET pool_id = ?1, shard_id = ?2, lease_id = ?3, provider = ?4, status = ?5 WHERE run_id = ?6 AND tenant_id = ?7".to_string(),
                vec![
                    json!(run.pool_id),
                    json!(run.shard_id),
                    json!(run.lease_id),
                    json!(run.provider),
                    json!(run.status),
                    json!(run.run_id),
                    json!(run.tenant_id),
                ],
            ),
            (
                "INSERT OR IGNORE INTO outbox_dispatch (entry_id, run_id, tenant_id, dispatched, created_at) VALUES (?1, ?2, ?3, 0, ?4)".to_string(),
                vec![
                    json!(outbox.entry_id),
                    json!(outbox.run_id),
                    json!(outbox.tenant_id),
                    json!(outbox.created_at.to_rfc3339()),
                ],
            ),
        ],
        LedgerWalEntry::MarkOutboxDispatched {
            entry_id,
            run_id,
            tenant_id,
            status,
        } => vec![
            (
                "UPDATE outbox_dispatch SET dispatched = 1 WHERE entry_id = ?1 AND (?2 = '' OR tenant_id = ?2)".to_string(),
                vec![json!(entry_id), json!(tenant_id)],
            ),
            (
                "UPDATE execution_runs SET status = ?1 WHERE run_id = ?2 AND (?3 = '' OR tenant_id = ?3)".to_string(),
                vec![json!(status), json!(run_id), json!(tenant_id)],
            ),
        ],
        LedgerWalEntry::ClaimExecution {
            run_id,
            tenant_id,
            attempt_id,
            status,
        } => vec![(
            "UPDATE execution_runs SET attempt_id = ?1, status = ?2, heartbeat_at = ?3 WHERE run_id = ?4 AND (?5 = '' OR tenant_id = ?5)".to_string(),
            vec![
                json!(attempt_id),
                json!(status),
                json!(Utc::now().to_rfc3339()),
                json!(run_id),
                json!(tenant_id),
            ],
        )],
        LedgerWalEntry::CommitTerminalSuccess { run, attribution } => {
            let usage_str = serde_json::to_string(&attribution.usage).unwrap_or_else(|_| "{}".to_string());
            vec![
                (
                    "UPDATE execution_runs SET status = ?1, result_manifest_key = ?2, usage_json = ?3, completed_at = ?4 WHERE run_id = ?5 AND tenant_id = ?6".to_string(),
                    vec![
                        json!(run.status),
                        json!(run.result_manifest_key),
                        json!(usage_str),
                        json!(run.completed_at.map(|t| t.to_rfc3339())),
                        json!(run.run_id),
                        json!(run.tenant_id),
                    ],
                ),
                (
                    "INSERT OR IGNORE INTO attributions (attribution_id, tenant_id, run_id, pool_id, shard_id, provider, model, usage_json, recorded_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)".to_string(),
                    vec![
                        json!(attribution.attribution_id),
                        json!(attribution.tenant_id),
                        json!(attribution.run_id),
                        json!(attribution.pool_id),
                        json!(attribution.shard_id),
                        json!(attribution.provider),
                        json!(attribution.model),
                        json!(usage_str),
                        json!(attribution.recorded_at.to_rfc3339()),
                    ],
                ),
            ]
        }
        LedgerWalEntry::EnsureDispatchedUnclaimed { run_id, tenant_id } => vec![
            (
                "UPDATE execution_runs SET status = ?2 WHERE run_id = ?1 AND (?3 = '' OR tenant_id = ?3)".to_string(),
                vec![json!(run_id), json!(RunStatus::Dispatched), json!(tenant_id)],
            ),
            (
                "UPDATE outbox_dispatch SET dispatched = 1 WHERE run_id = ?1 AND (?2 = '' OR tenant_id = ?2)".to_string(),
                vec![json!(run_id), json!(tenant_id)],
            ),
        ],
        LedgerWalEntry::SetTenantTier { assignment } => vec![
            (
                "INSERT INTO account_tier_assignments (tenant_id, account_id, tier_id, custom_max_shards, custom_daily_run_limit, custom_daily_token_limit) VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(tenant_id) DO UPDATE SET account_id = COALESCE(excluded.account_id, account_tier_assignments.account_id), tier_id = excluded.tier_id, custom_max_shards = excluded.custom_max_shards, custom_daily_run_limit = excluded.custom_daily_run_limit, custom_daily_token_limit = excluded.custom_daily_token_limit, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')".to_string(),
                vec![
                    json!(assignment.tenant_id),
                    json!(assignment.account_id),
                    json!(assignment.tier.as_str()),
                    json!(assignment.custom_max_shards),
                    json!(assignment.custom_daily_run_limit),
                    json!(assignment.custom_daily_token_limit),
                ],
            ),
            (
                "UPDATE tenants SET plan_tier = ?2 WHERE tenant_id = ?1".to_string(),
                vec![json!(assignment.tenant_id), json!(assignment.tier.as_str())],
            ),
        ],
        LedgerWalEntry::SetShardQuota { quota } => vec![(
            "INSERT INTO shard_quotas (tenant_id, shard_id, window_date, daily_run_limit, daily_token_limit, runs_used, tokens_used) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT(tenant_id, shard_id) DO UPDATE SET window_date = excluded.window_date, daily_run_limit = excluded.daily_run_limit, daily_token_limit = excluded.daily_token_limit, runs_used = excluded.runs_used, tokens_used = excluded.tokens_used, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')".to_string(),
            vec![
                json!(quota.tenant_id),
                json!(quota.shard_id),
                json!(quota.window_date),
                json!(quota.daily_run_limit),
                json!(quota.daily_token_limit),
                json!(quota.runs_used),
                json!(quota.tokens_used),
            ],
        )],
        LedgerWalEntry::RecordQuotaUsage {
            tenant_id,
            shard_id,
            window_date,
            runs_delta,
            tokens_delta,
        } => {
            let mut stmts = vec![(
                "INSERT INTO tenant_usage_counters (tenant_id, window_date, runs_used, tokens_used) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(tenant_id, window_date) DO UPDATE SET runs_used = tenant_usage_counters.runs_used + excluded.runs_used, tokens_used = tenant_usage_counters.tokens_used + excluded.tokens_used, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')".to_string(),
                vec![
                    json!(tenant_id),
                    json!(window_date),
                    json!(runs_delta),
                    json!(tokens_delta),
                ],
            )];
            if !shard_id.is_empty() {
                stmts.push((
                    "INSERT INTO shard_quotas (tenant_id, shard_id, window_date, runs_used, tokens_used) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(tenant_id, shard_id) DO UPDATE SET runs_used = CASE WHEN shard_quotas.window_date = excluded.window_date THEN shard_quotas.runs_used + excluded.runs_used ELSE excluded.runs_used END, tokens_used = CASE WHEN shard_quotas.window_date = excluded.window_date THEN shard_quotas.tokens_used + excluded.tokens_used ELSE excluded.tokens_used END, window_date = excluded.window_date, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')".to_string(),
                    vec![
                        json!(tenant_id),
                        json!(shard_id),
                        json!(window_date),
                        json!(runs_delta),
                        json!(tokens_delta),
                    ],
                ));
            }
            stmts
        }
        LedgerWalEntry::InvalidateIdempotentRun { run_id, tenant_id } => vec![(
            "UPDATE execution_runs SET idempotency_key = NULL WHERE run_id = ?1 AND (?2 = '' OR tenant_id = ?2)".to_string(),
            vec![json!(run_id), json!(tenant_id)],
        )],
        LedgerWalEntry::UpdateTenantStatus { tenant_id, status } => {
            let d1_status = match status.as_str() {
                "active" | "restricted" => "active",
                _ => "suspended",
            };
            vec![(
                "UPDATE tenants SET status = ?2, lifecycle_status = ?3 WHERE tenant_id = ?1"
                    .to_string(),
                vec![json!(tenant_id), json!(d1_status), json!(status)],
            )]
        }
        LedgerWalEntry::UpsertPlatformSignup {
            account,
            tenant,
            token,
            assignment,
        } => {
            let scopes_json = token
                .scopes_override
                .as_ref()
                .and_then(|s| serde_json::to_string(s).ok());
            vec![
                (
                    "INSERT INTO accounts (account_id, email, display_name, password_hash, auth_provider, status, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, 'local_password', ?5, ?6, ?7) ON CONFLICT(account_id) DO UPDATE SET email = excluded.email, display_name = excluded.display_name, password_hash = COALESCE(excluded.password_hash, accounts.password_hash), status = excluded.status, updated_at = excluded.updated_at".to_string(),
                    vec![
                        json!(account.account_id),
                        json!(account.email),
                        json!(account.display_name),
                        json!(account.password_hash),
                        json!(account.status),
                        json!(account.created_at),
                        json!(account.updated_at),
                    ],
                ),
                (
                    "INSERT INTO tenants (tenant_id, name, slug, plan_tier, status, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(tenant_id) DO UPDATE SET name = excluded.name, slug = excluded.slug, plan_tier = excluded.plan_tier, status = excluded.status".to_string(),
                    vec![
                        json!(tenant.tenant_id),
                        json!(tenant.name),
                        json!(tenant.slug),
                        json!(tenant.plan_tier.as_str()),
                        json!(tenant.status),
                        json!(tenant.created_at),
                    ],
                ),
                (
                    "INSERT INTO tenant_memberships (membership_id, tenant_id, account_id, role_id, status, granted_by, created_at, updated_at) VALUES (?1, ?2, ?3, 'tenant_owner', 'active', ?3, ?4, ?4) ON CONFLICT(tenant_id, account_id) DO UPDATE SET role_id = excluded.role_id, status = excluded.status, updated_at = excluded.updated_at".to_string(),
                    vec![
                        json!(format!("mem_{}_{}", tenant.tenant_id, account.account_id)),
                        json!(tenant.tenant_id),
                        json!(account.account_id),
                        json!(account.created_at),
                    ],
                ),
                (
                    "INSERT INTO api_tokens (token_hash, token_id, tenant_id, account_id, role_id, label, scopes_override_json, expires_at, revoked_at, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) ON CONFLICT(token_hash) DO UPDATE SET role_id = excluded.role_id, label = excluded.label, scopes_override_json = excluded.scopes_override_json, expires_at = excluded.expires_at, revoked_at = excluded.revoked_at".to_string(),
                    vec![
                        json!(token.token_hash),
                        json!(token.token_id),
                        json!(token.tenant_id),
                        json!(token.account_id),
                        json!(token.role_id),
                        json!(token.label),
                        json!(scopes_json),
                        json!(token.expires_at),
                        json!(token.revoked_at),
                        json!(token.created_at),
                    ],
                ),
                (
                    "INSERT INTO account_tier_assignments (tenant_id, account_id, tier_id) VALUES (?1, ?2, ?3) ON CONFLICT(tenant_id) DO UPDATE SET account_id = COALESCE(excluded.account_id, account_tier_assignments.account_id), tier_id = excluded.tier_id, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')".to_string(),
                    vec![
                        json!(assignment.tenant_id),
                        json!(assignment.account_id),
                        json!(assignment.tier.as_str()),
                    ],
                ),
            ]
        }
        LedgerWalEntry::UpsertPlatformToken { token } => {
            let scopes_json = token
                .scopes_override
                .as_ref()
                .and_then(|s| serde_json::to_string(s).ok());
            vec![(
                "INSERT INTO api_tokens (token_hash, token_id, tenant_id, account_id, role_id, label, scopes_override_json, expires_at, revoked_at, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) ON CONFLICT(token_hash) DO UPDATE SET role_id = excluded.role_id, label = excluded.label, scopes_override_json = excluded.scopes_override_json, expires_at = excluded.expires_at, revoked_at = excluded.revoked_at".to_string(),
                vec![
                    json!(token.token_hash),
                    json!(token.token_id),
                    json!(token.tenant_id),
                    json!(token.account_id),
                    json!(token.role_id),
                    json!(token.label),
                    json!(scopes_json),
                    json!(token.expires_at),
                    json!(token.revoked_at),
                    json!(token.created_at),
                ],
            )]
        }
        LedgerWalEntry::RevokePlatformToken {
            token_hash,
            revoked_at,
        } => vec![
            (
                "UPDATE api_tokens SET revoked_at = ?2 WHERE token_hash = ?1".to_string(),
                vec![json!(token_hash), json!(revoked_at)],
            ),
            (
                "DELETE FROM tenant_tokens WHERE token_hash = ?1".to_string(),
                vec![json!(token_hash)],
            ),
        ],
        LedgerWalEntry::AppendPlatformAudit { record } => vec![(
            "INSERT OR IGNORE INTO auth_audit_log (event_id, tenant_id, actor_account_id, actor_role_id, action, target_type, target_id, outcome, reason, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)".to_string(),
            vec![
                json!(record.event_id),
                json!(record.tenant_id),
                json!(record.actor_account_id),
                json!(record.actor_role_id),
                json!(record.action),
                json!(record.target_type),
                json!(record.target_id),
                json!(record.outcome),
                json!(record.reason),
                json!(record.created_at),
            ],
        )],
    }
}

pub(super) fn parse_shard_row(row: &serde_json::Value) -> Option<Shard> {
    let shard_id = row.get("shard_id")?.as_str()?.to_string();
    let tenant_id = row.get("tenant_id")?.as_str()?.to_string();
    let provider: ProviderKind = serde_json::from_value(row.get("provider")?.clone()).ok()?;
    let max_concurrency = row
        .get("max_concurrency")
        .and_then(|v| v.as_u64())
        .unwrap_or(4) as usize;
    let revision = row
        .get("credential_revision")
        .and_then(|v| v.as_u64())
        .unwrap_or(1) as u32;
    let nonce_hex = row.get("credential_nonce_hex")?.as_str()?.to_string();
    let ciphertext_hex = row.get("credential_ciphertext_hex")?.as_str()?.to_string();
    let model_evidence: HashMap<String, ModelEvidence> = row
        .get("capabilities_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let provider_config: HashMap<String, String> = row
        .get("provider_config_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let enabled = row.get("enabled").and_then(|v| v.as_i64()).unwrap_or(1) != 0;
    let cooldown_until = row
        .get("cooldown_until")
        .and_then(|v| v.as_str())
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let availability = if !enabled {
        ShardAvailability::Revoked
    } else if let Some(until) = cooldown_until {
        if until > Utc::now() {
            ShardAvailability::Cooldown
        } else {
            ShardAvailability::Eligible
        }
    } else {
        ShardAvailability::Eligible
    };
    Some(Shard {
        shard_id,
        tenant_id,
        provider,
        credential: EncryptedCredential {
            revision,
            nonce_hex,
            ciphertext_hex,
        },
        model_evidence,
        availability,
        cooldown_until,
        max_concurrency,
        active_leases: Default::default(),
        failure_history: Vec::new(),
        provider_config,
    })
}

pub(super) fn parse_pool_row(row: &serde_json::Value) -> Option<WorkloadPool> {
    let pool_id = row.get("pool_id")?.as_str()?.to_string();
    let tenant_id = row.get("tenant_id")?.as_str()?.to_string();
    let name = row.get("name")?.as_str()?.to_string();
    let raw_policy = row.get("selection_policy")?;
    let policy: SelectionPolicy = serde_json::from_value(raw_policy.clone())
        .or_else(|_| {
            raw_policy
                .as_str()
                .ok_or_else(|| serde_json::Error::io(std::io::Error::other("not a string")))
                .and_then(serde_json::from_str)
        })
        .ok()?;
    let shard_ids: Vec<String> = row
        .get("shard_ids_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let required_capabilities: std::collections::BTreeSet<Capability> = row
        .get("required_capabilities_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let supported_models: std::collections::BTreeSet<String> = row
        .get("supported_models_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let max_pool_concurrency = row
        .get("max_pool_concurrency")
        .and_then(|v| v.as_u64())
        .unwrap_or(16) as usize;
    Some(WorkloadPool {
        pool_id,
        tenant_id,
        name,
        required_capabilities,
        supported_models,
        shard_ids,
        policy,
        max_pool_concurrency,
    })
}

pub(super) fn parse_run_row(row: &serde_json::Value) -> Option<ExecutionRun> {
    let run_id = row.get("run_id")?.as_str()?.to_string();
    let tenant_id = row.get("tenant_id")?.as_str()?.to_string();
    let model = row.get("model")?.as_str()?.to_string();
    let raw_status = row.get("status")?;
    let status: RunStatus = serde_json::from_value(raw_status.clone())
        .or_else(|_| {
            raw_status
                .as_str()
                .ok_or_else(|| serde_json::Error::io(std::io::Error::other("not a string")))
                .and_then(|s| {
                    serde_json::from_value(serde_json::Value::String(s.to_ascii_uppercase()))
                })
        })
        .ok()?;
    let provider: Option<ProviderKind> = row
        .get("provider")
        .filter(|v| !v.is_null())
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    let requested_provider: Option<ProviderKind> = match row.get("requested_provider") {
        Some(v) if v.is_null() => None,
        Some(v) => serde_json::from_value(v.clone()).ok(),
        None => provider,
    };
    let required_capabilities: Vec<Capability> = row
        .get("required_capabilities_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    let created_at = row
        .get("created_at")
        .and_then(|v| v.as_str())
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(Utc::now);
    let completed_at = row
        .get("completed_at")
        .and_then(|v| v.as_str())
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc));
    let usage: Option<UsageRecord> = row
        .get("usage_json")
        .and_then(|v| v.as_str())
        .and_then(|s| serde_json::from_str(s).ok());
    Some(ExecutionRun {
        run_id,
        tenant_id,
        application_id: row
            .get("application_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        tenant_application_id: row
            .get("tenant_application_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        installation_epoch: row.get("installation_epoch").and_then(|v| v.as_u64()),
        idempotency_key: row
            .get("idempotency_key")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        pool_id: row
            .get("pool_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        requested_pool_id: row
            .get("requested_pool_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        shard_id: row
            .get("shard_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        lease_id: row
            .get("lease_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        provider,
        requested_provider,
        model,
        required_capabilities,
        status,
        attempt_id: row
            .get("attempt_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        result_manifest_key: row
            .get("result_manifest_key")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        usage,
        error_message: row
            .get("error_message")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        created_at,
        completed_at,
    })
}
