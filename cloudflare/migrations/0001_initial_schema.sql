-- [LAYER: INFRASTRUCTURE]
-- GALXAI Cloudflare D1 Authoritative Control-Plane Schema

CREATE TABLE IF NOT EXISTS tenant_tokens (
    token_hash TEXT PRIMARY KEY,
    tenant_id TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE IF NOT EXISTS shards (
    shard_id TEXT PRIMARY KEY,
    tenant_id TEXT NOT NULL,
    provider TEXT NOT NULL,
    max_concurrency INTEGER NOT NULL DEFAULT 4,
    credential_revision INTEGER NOT NULL,
    credential_nonce_hex TEXT NOT NULL,
    credential_ciphertext_hex TEXT NOT NULL,
    capabilities_json TEXT NOT NULL,
    provider_config_json TEXT NOT NULL DEFAULT '{}',
    enabled INTEGER NOT NULL DEFAULT 1,
    cooldown_until TEXT,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_shards_tenant ON shards (tenant_id);

CREATE TABLE IF NOT EXISTS workload_pools (
    pool_id TEXT PRIMARY KEY,
    tenant_id TEXT NOT NULL,
    name TEXT NOT NULL,
    required_capabilities_json TEXT NOT NULL DEFAULT '[]',
    supported_models_json TEXT NOT NULL DEFAULT '[]',
    selection_policy TEXT NOT NULL,
    max_pool_concurrency INTEGER NOT NULL DEFAULT 16,
    shard_ids_json TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_pools_tenant ON workload_pools (tenant_id);

CREATE TABLE IF NOT EXISTS execution_runs (
    run_id TEXT PRIMARY KEY,
    tenant_id TEXT NOT NULL,
    idempotency_key TEXT,
    model TEXT NOT NULL,
    provider TEXT,
    pool_id TEXT,
    shard_id TEXT,
    lease_id TEXT,
    attempt_id TEXT,
    status TEXT NOT NULL,
    result_manifest_key TEXT,
    usage_json TEXT,
    error_message TEXT,
    created_at TEXT NOT NULL,
    heartbeat_at TEXT,
    completed_at TEXT
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_runs_tenant_idem
    ON execution_runs (tenant_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_runs_status ON execution_runs (status, created_at);

CREATE TABLE IF NOT EXISTS outbox_dispatch (
    entry_id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL,
    tenant_id TEXT NOT NULL,
    dispatched INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_outbox_pending ON outbox_dispatch (dispatched, created_at);

CREATE TABLE IF NOT EXISTS attributions (
    attribution_id TEXT PRIMARY KEY,
    tenant_id TEXT NOT NULL,
    run_id TEXT NOT NULL,
    pool_id TEXT NOT NULL,
    shard_id TEXT NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    usage_json TEXT NOT NULL,
    recorded_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_attr_tenant ON attributions (tenant_id, recorded_at);

