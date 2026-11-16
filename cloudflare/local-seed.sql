-- [LAYER: INFRASTRUCTURE]
-- Local-only D1 seed for internal testing (`wrangler d1 execute galxai-ledger-local --local --config wrangler.local.toml --file=local-seed.sql`).
-- NEVER place dev tokens inside `cloudflare/migrations/`.

INSERT OR IGNORE INTO accounts (account_id, email, display_name, auth_provider, status)
VALUES ('acct_local_dev', 'dev@galx.local', 'Local Dev Owner', 'local_dev', 'active');

INSERT OR IGNORE INTO tenants (tenant_id, name, slug, plan_tier, status)
VALUES ('tenant_A', 'Local Tenant A', 'tenant-a', 'enterprise', 'active');

INSERT OR IGNORE INTO tenant_memberships (membership_id, tenant_id, account_id, role_id, status)
VALUES ('mem_local_dev', 'tenant_A', 'acct_local_dev', 'tenant_owner', 'active');

-- Token: tok_tenant_a_secret (SHA-256)
INSERT OR IGNORE INTO api_tokens (token_hash, token_id, tenant_id, account_id, role_id, label)
VALUES (
    '4df7b5e3657488edb6b4a0520b3ac0404627395c00bcf18a08993c54063e9d0d',
    'tok_local_dev_a',
    'tenant_A',
    'acct_local_dev',
    'tenant_owner',
    'local-dev-owner'
);

INSERT OR IGNORE INTO tenant_tokens (token_hash, tenant_id)
VALUES (
    '4df7b5e3657488edb6b4a0520b3ac0404627395c00bcf18a08993c54063e9d0d',
    'tenant_A'
);
