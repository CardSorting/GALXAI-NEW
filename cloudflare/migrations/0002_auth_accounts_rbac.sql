-- [LAYER: INFRASTRUCTURE]
-- GALXAI Cloudflare D1 Auth, Accounts, and Separation of Roles & Responsibilities (RBAC)

-- 1. Accounts & Tenants
CREATE TABLE IF NOT EXISTS accounts (
    account_id TEXT PRIMARY KEY,
    email TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL,
    auth_provider TEXT NOT NULL DEFAULT 'cloudflare_access',
    external_subject TEXT,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'suspended', 'deleted')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_accounts_subject ON accounts (auth_provider, external_subject);

CREATE TABLE IF NOT EXISTS tenants (
    tenant_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    plan_tier TEXT NOT NULL DEFAULT 'standard' CHECK (plan_tier IN ('free', 'standard', 'pro', 'enterprise')),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'suspended')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

-- 2. Roles, Permissions, and Separation of Duties
CREATE TABLE IF NOT EXISTS roles (
    role_id TEXT PRIMARY KEY,
    description TEXT NOT NULL,
    is_system INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS permissions (
    permission_id TEXT PRIMARY KEY,
    resource TEXT NOT NULL,
    action TEXT NOT NULL,
    description TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS role_permissions (
    role_id TEXT NOT NULL REFERENCES roles(role_id) ON DELETE CASCADE,
    permission_id TEXT NOT NULL REFERENCES permissions(permission_id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

-- Seed canonical roles enforcing separation of responsibilities
INSERT OR IGNORE INTO roles (role_id, description, is_system) VALUES
    ('tenant_owner', 'Full tenant governance, billing, membership, and emergency override', 1),
    ('security_admin', 'Manages API tokens, member roles, and security audit logs without submitting runs', 1),
    ('platform_operator', 'Manages provider shards, workload pools, and JoyRide cache without IAM/token access', 1),
    ('inference_developer', 'Submits inference runs and reads results/artifacts without modifying infra or IAM', 1),
    ('auditor_readonly', 'Read-only access to runs, usage attribution, infra topology, and audit logs', 1),
    ('service_worker', 'Non-human machine role scoped strictly to run execution and artifact retrieval', 1);

-- Seed fine-grained permissions
INSERT OR IGNORE INTO permissions (permission_id, resource, action, description) VALUES
    ('accounts:read', 'accounts', 'read', 'View account profile and tenant metadata'),
    ('accounts:write', 'accounts', 'write', 'Update account profile and tenant settings'),
    ('members:read', 'members', 'read', 'List tenant memberships and assigned roles'),
    ('members:write', 'members', 'write', 'Invite, update role, or revoke tenant memberships'),
    ('tokens:read', 'tokens', 'read', 'List scoped API tokens (metadata only)'),
    ('tokens:write', 'tokens', 'write', 'Issue or revoke scoped API tokens'),
    ('shards:read', 'shards', 'read', 'Inspect provider shards and cooldown state'),
    ('shards:write', 'shards', 'write', 'Register, rotate, or revoke provider shards'),
    ('pools:read', 'pools', 'read', 'Inspect workload pools and routing policies'),
    ('pools:write', 'pools', 'write', 'Create or update workload pools'),
    ('runs:read', 'runs', 'read', 'Inspect run status and live event streams'),
    ('runs:execute', 'runs', 'execute', 'Submit inference and AgentEngine runs'),
    ('artifacts:read', 'artifacts', 'read', 'Read R2 results, manifests, and CAS blobs'),
    ('artifacts:write', 'artifacts', 'write', 'Write or garbage-collect CAS blobs'),
    ('usage:read', 'usage', 'read', 'Read token usage and cost attribution records'),
    ('cache:read', 'cache', 'read', 'Inspect JoyRide cache stats and key explanations'),
    ('cache:write', 'cache', 'write', 'Invalidate JoyRide cache entries'),
    ('audit:read', 'audit', 'read', 'Read security and authorization audit logs');

-- Map permissions to roles (Separation of Responsibilities)
-- tenant_owner: all permissions
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT 'tenant_owner', permission_id FROM permissions;

-- security_admin: IAM, tokens, audit, and read-only shard visibility (no runs:execute, no artifacts:read)
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('security_admin', 'accounts:read'),
    ('security_admin', 'accounts:write'),
    ('security_admin', 'members:read'),
    ('security_admin', 'members:write'),
    ('security_admin', 'tokens:read'),
    ('security_admin', 'tokens:write'),
    ('security_admin', 'shards:read'),
    ('security_admin', 'audit:read');

-- platform_operator: shards, pools, cache, and run/usage observability (no IAM/tokens)
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('platform_operator', 'accounts:read'),
    ('platform_operator', 'shards:read'),
    ('platform_operator', 'shards:write'),
    ('platform_operator', 'pools:read'),
    ('platform_operator', 'pools:write'),
    ('platform_operator', 'runs:read'),
    ('platform_operator', 'usage:read'),
    ('platform_operator', 'cache:read'),
    ('platform_operator', 'cache:write');

-- inference_developer: execute runs, read runs/artifacts/pools/usage (no shard/pool/IAM writes)
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('inference_developer', 'accounts:read'),
    ('inference_developer', 'pools:read'),
    ('inference_developer', 'runs:read'),
    ('inference_developer', 'runs:execute'),
    ('inference_developer', 'artifacts:read'),
    ('inference_developer', 'artifacts:write'),
    ('inference_developer', 'usage:read'),
    ('inference_developer', 'cache:read');

-- auditor_readonly: read-only compliance & telemetry
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('auditor_readonly', 'accounts:read'),
    ('auditor_readonly', 'members:read'),
    ('auditor_readonly', 'tokens:read'),
    ('auditor_readonly', 'shards:read'),
    ('auditor_readonly', 'pools:read'),
    ('auditor_readonly', 'runs:read'),
    ('auditor_readonly', 'usage:read'),
    ('auditor_readonly', 'cache:read'),
    ('auditor_readonly', 'audit:read');

-- service_worker: machine-to-machine inference execution only
INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES
    ('service_worker', 'runs:read'),
    ('service_worker', 'runs:execute'),
    ('service_worker', 'artifacts:read');

-- 3. Account-to-Tenant Memberships
CREATE TABLE IF NOT EXISTS tenant_memberships (
    membership_id TEXT PRIMARY KEY,
    tenant_id TEXT NOT NULL REFERENCES tenants(tenant_id) ON DELETE CASCADE,
    account_id TEXT NOT NULL REFERENCES accounts(account_id) ON DELETE CASCADE,
    role_id TEXT NOT NULL REFERENCES roles(role_id),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'invited', 'revoked')),
    granted_by TEXT REFERENCES accounts(account_id),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (tenant_id, account_id)
);
CREATE INDEX IF NOT EXISTS idx_memberships_account ON tenant_memberships (account_id, status);

-- 4. Role-Scoped API Tokens (compatible alongside legacy tenant_tokens)
CREATE TABLE IF NOT EXISTS api_tokens (
    token_hash TEXT PRIMARY KEY,
    token_id TEXT NOT NULL UNIQUE,
    tenant_id TEXT NOT NULL,
    account_id TEXT REFERENCES accounts(account_id) ON DELETE SET NULL,
    role_id TEXT NOT NULL REFERENCES roles(role_id),
    label TEXT NOT NULL DEFAULT 'default',
    scopes_override_json TEXT,
    expires_at TEXT,
    revoked_at TEXT,
    last_used_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_api_tokens_tenant ON api_tokens (tenant_id, revoked_at);

-- 5. Edge Auth Sessions & Security Audit Log
CREATE TABLE IF NOT EXISTS auth_sessions (
    session_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(account_id) ON DELETE CASCADE,
    tenant_id TEXT NOT NULL,
    role_id TEXT NOT NULL REFERENCES roles(role_id),
    token_hash TEXT NOT NULL UNIQUE,
    expires_at TEXT NOT NULL,
    revoked_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_auth_sessions_account ON auth_sessions (account_id, expires_at);

CREATE TABLE IF NOT EXISTS auth_audit_log (
    event_id TEXT PRIMARY KEY,
    tenant_id TEXT NOT NULL,
    actor_account_id TEXT,
    actor_role_id TEXT,
    action TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id TEXT,
    outcome TEXT NOT NULL CHECK (outcome IN ('allowed', 'denied')),
    reason TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_auth_audit_tenant ON auth_audit_log (tenant_id, created_at);

