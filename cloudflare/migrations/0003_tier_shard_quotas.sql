-- [LAYER: INFRASTRUCTURE]
-- GALXAI Cloudflare D1 Tiered Inference Usage & Account Shard Quotas

-- 1. Canonical Inference Tiers (maps to tenants.plan_tier and per-account overrides)
CREATE TABLE IF NOT EXISTS inference_tiers (
    tier_id TEXT PRIMARY KEY CHECK (tier_id IN ('free', 'standard', 'pro', 'enterprise')),
    display_name TEXT NOT NULL,
    max_shards INTEGER NOT NULL,
    max_concurrency_per_shard INTEGER NOT NULL,
    daily_run_limit INTEGER NOT NULL,
    daily_token_limit INTEGER NOT NULL,
    monthly_token_limit INTEGER NOT NULL,
    allow_agent_runtime INTEGER NOT NULL DEFAULT 0,
    allow_selective_bypass INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

INSERT OR IGNORE INTO inference_tiers (
    tier_id, display_name, max_shards, max_concurrency_per_shard,
    daily_run_limit, daily_token_limit, monthly_token_limit,
    allow_agent_runtime, allow_selective_bypass
) VALUES
    ('free', 'Free Tier', 2, 2, 100, 100000, 1000000, 0, 1),
    ('standard', 'Standard Tier', 10, 16, 5000, 5000000, 50000000, 1, 1),
    ('pro', 'Pro Tier', 50, 32, 50000, 50000000, 500000000, 1, 1),
    ('enterprise', 'Enterprise Tier', 500, 128, 1000000, 1000000000, 10000000000, 1, 1);

-- 2. Account / Tenant Tier Assignments (with optional custom quota overrides)
CREATE TABLE IF NOT EXISTS account_tier_assignments (
    tenant_id TEXT PRIMARY KEY,
    account_id TEXT REFERENCES accounts(account_id) ON DELETE SET NULL,
    tier_id TEXT NOT NULL DEFAULT 'standard' REFERENCES inference_tiers(tier_id),
    custom_max_shards INTEGER,
    custom_daily_run_limit INTEGER,
    custom_daily_token_limit INTEGER,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_tier_assign_account ON account_tier_assignments (account_id);

-- 3. Daily Tenant Inference Usage Counters (atomic edge & container quota enforcement)
CREATE TABLE IF NOT EXISTS tenant_usage_counters (
    tenant_id TEXT NOT NULL,
    window_date TEXT NOT NULL, -- YYYY-MM-DD (UTC)
    runs_used INTEGER NOT NULL DEFAULT 0,
    tokens_used INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (tenant_id, window_date)
);

-- 4. Per-Shard Quotas & Usage Counters (prevents single-shard spend exhaustion)
CREATE TABLE IF NOT EXISTS shard_quotas (
    tenant_id TEXT NOT NULL,
    shard_id TEXT NOT NULL,
    window_date TEXT NOT NULL DEFAULT '', -- YYYY-MM-DD (UTC)
    daily_run_limit INTEGER,
    daily_token_limit INTEGER,
    runs_used INTEGER NOT NULL DEFAULT 0,
    tokens_used INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (tenant_id, shard_id)
);
CREATE INDEX IF NOT EXISTS idx_shard_quotas_tenant ON shard_quotas (tenant_id, window_date);

