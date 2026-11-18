-- [LAYER: INFRASTRUCTURE]
-- Commission 19 Three-Boundary Isolation Schema:
-- Extends tenants, execution_runs, api_tokens, and edge CMS tables with Tenant/Application/Installation
-- identity, lifecycle status, monotonic generation epoch, and attribution telemetry tables.

ALTER TABLE tenants
    ADD COLUMN lifecycle_status TEXT NOT NULL DEFAULT 'active'
    CHECK (lifecycle_status IN ('active', 'restricted', 'suspended', 'quarantined', 'terminated'));

ALTER TABLE execution_runs
    ADD COLUMN application_id TEXT;
ALTER TABLE execution_runs
    ADD COLUMN tenant_application_id TEXT;
ALTER TABLE execution_runs
    ADD COLUMN installation_epoch INTEGER;

CREATE INDEX IF NOT EXISTS idx_execution_runs_boundary
    ON execution_runs (tenant_id, application_id, tenant_application_id, created_at DESC);

ALTER TABLE api_tokens
    ADD COLUMN application_id TEXT;
ALTER TABLE api_tokens
    ADD COLUMN tenant_application_id TEXT;

CREATE INDEX IF NOT EXISTS idx_api_tokens_boundary
    ON api_tokens (tenant_id, application_id, tenant_application_id);

ALTER TABLE cms_order_tracking_cache
    ADD COLUMN tenant_id TEXT;
CREATE INDEX IF NOT EXISTS idx_cms_order_tracking_tenant
    ON cms_order_tracking_cache (tenant_id, site_slug, order_id);

ALTER TABLE cms_edge_carts
    ADD COLUMN tenant_id TEXT;
CREATE INDEX IF NOT EXISTS idx_cms_edge_carts_tenant
    ON cms_edge_carts (tenant_id, site_slug);

ALTER TABLE cms_email_messages
    ADD COLUMN tenant_id TEXT;
CREATE INDEX IF NOT EXISTS idx_cms_email_messages_tenant
    ON cms_email_messages (tenant_id, site_slug, created_at DESC);

CREATE TABLE IF NOT EXISTS applications (
    application_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    owner_scope_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'degraded', 'suspended', 'retired')),
    current_version TEXT NOT NULL DEFAULT '1.0.0',
    published_versions_json TEXT NOT NULL DEFAULT '["1.0.0"]',
    dependencies_json TEXT NOT NULL DEFAULT '[]',
    resource_budget_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE IF NOT EXISTS tenant_application_installations (
    tenant_application_id TEXT PRIMARY KEY,
    tenant_id TEXT NOT NULL,
    application_id TEXT NOT NULL,
    linked_cms_app_id TEXT,
    lifecycle_state TEXT NOT NULL DEFAULT 'installed'
        CHECK (lifecycle_state IN ('installed', 'configured', 'active', 'degraded', 'failed', 'suspended', 'quarantined', 'recovering', 'upgrading', 'uninstalled')),
    installed_version TEXT NOT NULL DEFAULT '1.0.0',
    previous_version TEXT,
    generation_epoch INTEGER NOT NULL DEFAULT 1,
    allowed_pool_ids_json TEXT NOT NULL DEFAULT '[]',
    config_json TEXT NOT NULL DEFAULT '{}',
    limits_json TEXT NOT NULL DEFAULT '{}',
    consecutive_failures INTEGER NOT NULL DEFAULT 0,
    total_failures INTEGER NOT NULL DEFAULT 0,
    last_failure_classification TEXT,
    last_failure_reason TEXT,
    recovery_status TEXT NOT NULL DEFAULT 'healthy',
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_installations_tenant_app
    ON tenant_application_installations (tenant_id, application_id, lifecycle_state);

CREATE TABLE IF NOT EXISTS isolation_attribution_events (
    event_id TEXT PRIMARY KEY,
    tenant_id TEXT NOT NULL,
    application_id TEXT,
    tenant_application_id TEXT,
    execution_id TEXT,
    job_id TEXT,
    boundary TEXT NOT NULL,
    classification TEXT NOT NULL,
    recovery_status TEXT NOT NULL,
    action TEXT NOT NULL,
    outcome TEXT NOT NULL,
    detail TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_isolation_events_tenant
    ON isolation_attribution_events (tenant_id, application_id, tenant_application_id, created_at DESC);
