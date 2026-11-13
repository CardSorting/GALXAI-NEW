// [LAYER: DOMAIN]
//! Tier-based inference usage and per-shard quota policies (pure, zero-I/O).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InferenceTierKind {
    Free,
    #[default]
    Standard,
    Pro,
    Enterprise,
}

impl InferenceTierKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Standard => "standard",
            Self::Pro => "pro",
            Self::Enterprise => "enterprise",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "free" => Some(Self::Free),
            "standard" => Some(Self::Standard),
            "pro" => Some(Self::Pro),
            "enterprise" => Some(Self::Enterprise),
            _ => None,
        }
    }

    pub fn max_cms_apps(self) -> usize {
        match self {
            Self::Free => 5,
            Self::Standard => 25,
            Self::Pro => 100,
            Self::Enterprise => 1_000,
        }
    }

    pub fn policy(self) -> InferenceTierPolicy {
        match self {
            Self::Free => InferenceTierPolicy {
                tier: Self::Free,
                max_shards: 2,
                max_concurrency_per_shard: 2,
                daily_run_limit: 100,
                daily_token_limit: 100_000,
                monthly_token_limit: 1_000_000,
                allow_agent_runtime: false,
                allow_selective_bypass: true,
            },
            Self::Standard => InferenceTierPolicy {
                tier: Self::Standard,
                max_shards: 10,
                max_concurrency_per_shard: 16,
                daily_run_limit: 5_000,
                daily_token_limit: 5_000_000,
                monthly_token_limit: 50_000_000,
                allow_agent_runtime: true,
                allow_selective_bypass: true,
            },
            Self::Pro => InferenceTierPolicy {
                tier: Self::Pro,
                max_shards: 50,
                max_concurrency_per_shard: 32,
                daily_run_limit: 50_000,
                daily_token_limit: 50_000_000,
                monthly_token_limit: 500_000_000,
                allow_agent_runtime: true,
                allow_selective_bypass: true,
            },
            Self::Enterprise => InferenceTierPolicy {
                tier: Self::Enterprise,
                max_shards: 500,
                max_concurrency_per_shard: 128,
                daily_run_limit: 1_000_000,
                daily_token_limit: 1_000_000_000,
                monthly_token_limit: 10_000_000_000,
                allow_agent_runtime: true,
                allow_selective_bypass: true,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InferenceTierPolicy {
    pub tier: InferenceTierKind,
    pub max_shards: usize,
    pub max_concurrency_per_shard: usize,
    pub daily_run_limit: u64,
    pub daily_token_limit: u64,
    pub monthly_token_limit: u64,
    pub allow_agent_runtime: bool,
    pub allow_selective_bypass: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountTierQuota {
    pub tenant_id: String,
    pub account_id: Option<String>,
    pub tier: InferenceTierKind,
    pub custom_max_shards: Option<usize>,
    pub custom_daily_run_limit: Option<u64>,
    pub custom_daily_token_limit: Option<u64>,
}

impl AccountTierQuota {
    pub fn default_for_tenant(tenant_id: impl Into<String>) -> Self {
        Self {
            tenant_id: tenant_id.into(),
            account_id: None,
            tier: InferenceTierKind::Standard,
            custom_max_shards: None,
            custom_daily_run_limit: None,
            custom_daily_token_limit: None,
        }
    }

    pub fn effective_policy(&self) -> InferenceTierPolicy {
        let mut policy = self.tier.policy();
        if let Some(m) = self.custom_max_shards {
            policy.max_shards = m;
        }
        if let Some(r) = self.custom_daily_run_limit {
            policy.daily_run_limit = r;
        }
        if let Some(t) = self.custom_daily_token_limit {
            policy.daily_token_limit = t;
        }
        policy
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShardQuotaState {
    pub tenant_id: String,
    pub shard_id: String,
    pub window_date: String,
    pub daily_run_limit: Option<u64>,
    pub daily_token_limit: Option<u64>,
    pub runs_used: u64,
    pub tokens_used: u64,
}
