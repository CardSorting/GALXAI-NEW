// [LAYER: INFRASTRUCTURE]
// Self-service platform sign-up, login, logout, and role-scoped API token management at Cloudflare Edge.
import {
  type AuthPrincipal,
  type Env,
  constantTimeEqual,
  edgeSha256Hex,
  recordAuthAudit,
} from "./worker_auth";
import { edgeErrorJson, safeJsonParse, tryParseJsonObject } from "./shared";

const PBKDF2_ITERATIONS = 100_000;

function toHex(bytes: Uint8Array): string {
  return Array.from(bytes)
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

function fromHex(hex: string): Uint8Array<ArrayBuffer> | null {
  if (!/^[0-9a-f]+$/i.test(hex) || hex.length % 2 !== 0) return null;
  const out = new Uint8Array(new ArrayBuffer(hex.length / 2));
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

async function hashEdgePassword(password: string, saltHex?: string): Promise<string> {
  const salt: Uint8Array<ArrayBuffer> = saltHex
    ? fromHex(saltHex)!
    : crypto.getRandomValues(new Uint8Array(new ArrayBuffer(16)));
  const keyMaterial = await crypto.subtle.importKey(
    "raw",
    new TextEncoder().encode(password),
    "PBKDF2",
    false,
    ["deriveBits"]
  );
  const bits = await crypto.subtle.deriveBits(
    { name: "PBKDF2", salt, iterations: PBKDF2_ITERATIONS, hash: "SHA-256" },
    keyMaterial,
    256
  );
  return `pbkdf2$${PBKDF2_ITERATIONS}$${toHex(salt)}$${toHex(new Uint8Array(bits))}`;
}

async function verifyEdgePassword(password: string, stored: string | null): Promise<boolean> {
  if (!stored) return false;
  const parts = stored.split("$");
  if (parts.length !== 4 || parts[0] !== "pbkdf2") return false;
  const saltHex = parts[2];
  if (!fromHex(saltHex)) return false;
  const actual = await hashEdgePassword(password, saltHex);
  return constantTimeEqual(actual, stored);
}

function normalizeEmail(raw: unknown): string | null {
  if (typeof raw !== "string") return null;
  const trimmed = raw.trim().toLowerCase();
  if (!trimmed || trimmed.length > 254) return null;
  const at = trimmed.indexOf("@");
  if (at <= 0 || at === trimmed.length - 1) return null;
  const domain = trimmed.slice(at + 1);
  if (!domain.includes(".") || domain.startsWith(".") || domain.endsWith(".") || /\s/.test(trimmed)) {
    return null;
  }
  return trimmed;
}

function slugifyTenant(name: string): string {
  const cleaned = name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 40);
  return cleaned || "workspace";
}

function randomToken(prefix: string): string {
  const bytes = crypto.getRandomValues(new Uint8Array(24));
  return `${prefix}${toHex(bytes)}`;
}

async function fetchRolePermissions(env: Env, roleId: string): Promise<string[]> {
  const rows = await env.DB.prepare(
    `SELECT permission_id FROM role_permissions WHERE role_id = ?1`
  )
    .bind(roleId)
    .all<{ permission_id: string }>();
  return (rows.results ?? []).map((r) => r.permission_id);
}

export async function handlePublicEdgeAuthRoutes(
  request: Request,
  url: URL,
  env: Env
): Promise<Response | null> {
  if (url.pathname === "/v1/auth/signup" && request.method === "POST") {
    const body = tryParseJsonObject(await request.text()) as {
      email?: unknown;
      display_name?: unknown;
      password?: unknown;
      workspace_name?: unknown;
      plan_tier?: unknown;
    } | null;
    if (!body) return edgeErrorJson(400, "bad_request", "invalid JSON body");

    const email = normalizeEmail(body.email);
    if (!email) return edgeErrorJson(400, "bad_request", "valid email is required");
    const displayName = typeof body.display_name === "string" ? body.display_name.trim() : "";
    if (!displayName || displayName.length > 120) {
      return edgeErrorJson(400, "bad_request", "display_name must be 1-120 characters");
    }
    const password = typeof body.password === "string" ? body.password : "";
    if (password.length < 8 || password.length > 256) {
      return edgeErrorJson(400, "bad_request", "password must be 8-256 characters");
    }
    const requestedTier =
      typeof body.plan_tier === "string" ? body.plan_tier.trim().toLowerCase() : "standard";
    if (requestedTier === "enterprise") {
      return edgeErrorJson(
        403,
        "forbidden",
        "enterprise tier requires administrator provisioning"
      );
    }
    const planTier = ["free", "standard", "pro"].includes(requestedTier)
      ? requestedTier
      : "standard";

    const existing = await env.DB.prepare(
      `SELECT account_id FROM accounts WHERE LOWER(email) = ?1 LIMIT 1`
    )
      .bind(email)
      .first<{ account_id: string }>();
    if (existing) {
      return edgeErrorJson(409, "conflict", "an account with this email already exists");
    }

    const accountId = `acct_${crypto.randomUUID().replace(/-/g, "").slice(0, 16)}`;
    const tenantId = `ten_${crypto.randomUUID().replace(/-/g, "").slice(0, 12)}`;
    const workspaceName =
      typeof body.workspace_name === "string" && body.workspace_name.trim()
        ? body.workspace_name.trim().slice(0, 120)
        : `${displayName}'s Workspace`;
    const tenantSlug = `${slugifyTenant(workspaceName)}-${tenantId.slice(4, 10)}`;
    const passwordHash = await hashEdgePassword(password);

    const bearerToken = randomToken("gx_tok_");
    const tokenHash = await edgeSha256Hex(bearerToken);
    const tokenId = `tok_${crypto.randomUUID().replace(/-/g, "").slice(0, 16)}`;
    const membershipId = `mem_${crypto.randomUUID().replace(/-/g, "").slice(0, 16)}`;
    const eventId = `aud_${crypto.randomUUID().replace(/-/g, "")}`;

    await env.DB.batch([
      env.DB.prepare(
        `INSERT INTO accounts (account_id, email, display_name, auth_provider, password_hash, status)
         VALUES (?1, ?2, ?3, 'edge_password', ?4, 'active')`
      ).bind(accountId, email, displayName, passwordHash),
      env.DB.prepare(
        `INSERT INTO tenants (tenant_id, name, slug, plan_tier, status)
         VALUES (?1, ?2, ?3, ?4, 'active')`
      ).bind(tenantId, workspaceName, tenantSlug, planTier),
      env.DB.prepare(
        `INSERT INTO tenant_memberships (membership_id, tenant_id, account_id, role_id, status)
         VALUES (?1, ?2, ?3, 'tenant_owner', 'active')`
      ).bind(membershipId, tenantId, accountId),
      env.DB.prepare(
        `INSERT INTO account_tier_assignments (tenant_id, account_id, tier_id)
         VALUES (?1, ?2, ?3)`
      ).bind(tenantId, accountId, planTier),
      env.DB.prepare(
        `INSERT INTO api_tokens (token_hash, token_id, tenant_id, account_id, role_id, label)
         VALUES (?1, ?2, ?3, ?4, 'tenant_owner', 'primary-owner')`
      ).bind(tokenHash, tokenId, tenantId, accountId),
      env.DB.prepare(
        `INSERT INTO tenant_tokens (token_hash, tenant_id) VALUES (?1, ?2)`
      ).bind(tokenHash, tenantId),
      env.DB.prepare(
        `INSERT INTO auth_audit_log (event_id, tenant_id, actor_account_id, actor_role_id, action, target_type, target_id, outcome)
         VALUES (?1, ?2, ?3, 'tenant_owner', 'auth.signup', 'account', ?3, 'allowed')`
      ).bind(eventId, tenantId, accountId),
    ]);

    const permissions = await fetchRolePermissions(env, "tenant_owner");
    const principal: AuthPrincipal = {
      tenantId,
      accountId,
      roleId: "tenant_owner",
      permissions,
    };
    await env.TOKEN_CACHE.put(`principal:${tokenHash}`, JSON.stringify(principal), {
      expirationTtl: 300,
    });

    return Response.json(
      {
        account_id: accountId,
        email,
        display_name: displayName,
        tenant_id: tenantId,
        tenant_name: workspaceName,
        tenant_slug: tenantSlug,
        plan_tier: planTier,
        role_id: "tenant_owner",
        permissions,
        token_id: tokenId,
        bearer_token: bearerToken,
        expires_at: null,
      },
      { status: 201 }
    );
  }

  if (url.pathname === "/v1/auth/login" && request.method === "POST") {
    const rawBody = await request.text();
    const body = tryParseJsonObject(rawBody) as {
      email?: unknown;
      password?: unknown;
      tenant_id?: unknown;
    } | null;
    if (!body) return edgeErrorJson(400, "bad_request", "invalid JSON body");

    const email = normalizeEmail(body.email);
    const password = typeof body.password === "string" ? body.password : "";
    if (password.length > 256) {
      return edgeErrorJson(400, "bad_request", "password exceeds maximum length");
    }
    if (!email || !password) {
      return edgeErrorJson(401, "unauthorized", "invalid email or password");
    }

    const acct = await env.DB.prepare(
      `SELECT account_id, email, display_name, password_hash, status
       FROM accounts WHERE LOWER(email) = ?1 LIMIT 1`
    )
      .bind(email)
      .first<{
        account_id: string;
        email: string;
        display_name: string;
        password_hash: string | null;
        status: string;
      }>();

    if (acct && acct.status !== "active") {
      await hashEdgePassword(password, "00112233445566778899aabbccddeeff");
      return edgeErrorJson(401, "unauthorized", "invalid email or password");
    }
    const usesOriginHash =
      Boolean(acct?.password_hash?.startsWith("$argon2")) ||
      Boolean(acct?.password_hash?.startsWith("v1$"));
    if ((!acct || usesOriginHash) && env.GALXAI_CONTAINER) {
      try {
        const containerId = env.GALXAI_CONTAINER.idFromName("galxai-primary");
        const originResp = await env.GALXAI_CONTAINER.get(containerId).fetch(
          new Request(url.toString(), {
            method: "POST",
            headers: { "content-type": "application/json" },
            body: rawBody,
          })
        );
        if (originResp.status !== 503) {
          return originResp;
        }
      } catch {
        // Origin unavailable; fall through to constant-time Edge failure response.
      }
    }
    if (!acct) {
      await hashEdgePassword(password, "00112233445566778899aabbccddeeff");
      return edgeErrorJson(401, "unauthorized", "invalid email or password");
    }
    const ok = await verifyEdgePassword(password, acct.password_hash);
    if (!ok) {
      return edgeErrorJson(401, "unauthorized", "invalid email or password");
    }

    const reqTenant =
      typeof body.tenant_id === "string" && body.tenant_id.trim() ? body.tenant_id.trim() : null;
    const membership = reqTenant
      ? await env.DB.prepare(
          `SELECT m.tenant_id, m.role_id, t.name AS tenant_name, t.slug AS tenant_slug, t.plan_tier
           FROM tenant_memberships m
           INNER JOIN tenants t ON t.tenant_id = m.tenant_id
           WHERE m.account_id = ?1 AND m.tenant_id = ?2 AND m.status = 'active' AND t.status = 'active'
           LIMIT 1`
        )
          .bind(acct.account_id, reqTenant)
          .first<{
            tenant_id: string;
            role_id: string;
            tenant_name: string;
            tenant_slug: string;
            plan_tier: string;
          }>()
      : await env.DB.prepare(
          `SELECT m.tenant_id, m.role_id, t.name AS tenant_name, t.slug AS tenant_slug, t.plan_tier
           FROM tenant_memberships m
           INNER JOIN tenants t ON t.tenant_id = m.tenant_id
           WHERE m.account_id = ?1 AND m.status = 'active' AND t.status = 'active'
           ORDER BY m.created_at ASC LIMIT 1`
        )
          .bind(acct.account_id)
          .first<{
            tenant_id: string;
            role_id: string;
            tenant_name: string;
            tenant_slug: string;
            plan_tier: string;
          }>();

    if (!membership) {
      return edgeErrorJson(403, "forbidden", "no active tenant workspace membership");
    }

    const sessionToken = randomToken("gx_sess_");
    const tokenHash = await edgeSha256Hex(sessionToken);
    const sessionId = `sess_${crypto.randomUUID().replace(/-/g, "").slice(0, 16)}`;
    const expiresAt = new Date(Date.now() + 24 * 3600 * 1000).toISOString();

    await env.DB.prepare(
      `INSERT INTO auth_sessions (session_id, account_id, tenant_id, role_id, token_hash, expires_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6)`
    )
      .bind(
        sessionId,
        acct.account_id,
        membership.tenant_id,
        membership.role_id,
        tokenHash,
        expiresAt
      )
      .run();

    const permissions = await fetchRolePermissions(env, membership.role_id);
    const principal: AuthPrincipal = {
      tenantId: membership.tenant_id,
      accountId: acct.account_id,
      roleId: membership.role_id,
      permissions,
    };
    await env.TOKEN_CACHE.put(`principal:${tokenHash}`, JSON.stringify(principal), {
      expirationTtl: 300,
    });
    await recordAuthAudit(
      env,
      principal,
      "auth.login",
      "session",
      sessionId,
      "allowed",
      null
    );

    return Response.json({
      account_id: acct.account_id,
      email: acct.email,
      display_name: acct.display_name,
      tenant_id: membership.tenant_id,
      tenant_name: membership.tenant_name,
      tenant_slug: membership.tenant_slug,
      plan_tier: membership.plan_tier,
      role_id: membership.role_id,
      permissions,
      token_id: sessionId,
      bearer_token: sessionToken,
      expires_at: expiresAt,
    });
  }

  return null;
}

export async function handleAuthedEdgeTokenRoutes(
  request: Request,
  url: URL,
  env: Env,
  principal: AuthPrincipal
): Promise<Response | null> {
  if (url.pathname === "/v1/auth/logout" && request.method === "POST") {
    const auth = request.headers.get("authorization") ?? "";
    const rawTok = auth.startsWith("Bearer ") ? auth.slice(7).trim() : "";
    if (rawTok) {
      const tokenHash = await edgeSha256Hex(rawTok);
      await env.DB.batch([
        env.DB.prepare(
          `UPDATE auth_sessions SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
           WHERE token_hash = ?1`
        ).bind(tokenHash),
        env.DB.prepare(
          `UPDATE api_tokens SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
           WHERE token_hash = ?1 AND tenant_id = ?2`
        ).bind(tokenHash, principal.tenantId),
        env.DB.prepare(`DELETE FROM tenant_tokens WHERE token_hash = ?1 AND tenant_id = ?2`).bind(
          tokenHash,
          principal.tenantId
        ),
      ]);
      await env.TOKEN_CACHE.delete(`principal:${tokenHash}`);
    }
    return new Response(null, { status: 204 });
  }

  if (url.pathname === "/v1/auth/tokens" && request.method === "GET") {
    const rows = await env.DB.prepare(
      `SELECT token_id, tenant_id, account_id, role_id, label, scopes_override_json, expires_at, revoked_at, created_at
       FROM api_tokens WHERE tenant_id = ?1 ORDER BY created_at DESC LIMIT 100`
    )
      .bind(principal.tenantId)
      .all<{
        token_id: string;
        tenant_id: string;
        account_id: string | null;
        role_id: string;
        label: string;
        scopes_override_json: string | null;
        expires_at: string | null;
        revoked_at: string | null;
        created_at: string;
      }>();
    const out = await Promise.all(
      (rows.results ?? []).map(async (r) => {
        let perms = await fetchRolePermissions(env, r.role_id);
        if (r.scopes_override_json) {
          const parsed = safeJsonParse(r.scopes_override_json);
          if (Array.isArray(parsed)) {
            const set = new Set(parsed.filter((x): x is string => typeof x === "string"));
            perms = perms.filter((p) => set.has(p));
          }
        }
        return {
          token_id: r.token_id,
          tenant_id: r.tenant_id,
          account_id: r.account_id,
          role_id: r.role_id,
          label: r.label,
          permissions: perms,
          expires_at: r.expires_at,
          revoked_at: r.revoked_at,
          created_at: r.created_at,
        };
      })
    );
    return Response.json(out);
  }

  if (url.pathname === "/v1/auth/tokens" && request.method === "POST") {
    const body = tryParseJsonObject(await request.text()) as {
      label?: unknown;
      role_id?: unknown;
      scopes_override?: unknown;
      expires_in_hours?: unknown;
    } | null;
    if (!body) return edgeErrorJson(400, "bad_request", "invalid JSON body");
    const label = typeof body.label === "string" ? body.label.trim() : "";
    if (!label || label.length > 80) {
      return edgeErrorJson(400, "bad_request", "label must be 1-80 characters");
    }
    const roleId = typeof body.role_id === "string" ? body.role_id.trim() : "";
    const rolePerms = await fetchRolePermissions(env, roleId);
    if (rolePerms.length === 0) {
      return edgeErrorJson(400, "bad_request", `unknown RBAC role '${roleId}'`);
    }
    if (roleId === "tenant_owner" && principal.roleId !== "tenant_owner") {
      return edgeErrorJson(403, "forbidden", "only tenant_owner can issue tenant_owner tokens");
    }
    let effective = rolePerms;
    let overrideJson: string | null = null;
    if (Array.isArray(body.scopes_override)) {
      const overrides = body.scopes_override.filter((s): s is string => typeof s === "string");
      effective = rolePerms.filter((p) => overrides.includes(p));
      if (effective.length === 0) {
        return edgeErrorJson(400, "bad_request", "scopes_override produced an empty permission set");
      }
      overrideJson = JSON.stringify(overrides);
    }
    if (effective.some((p) => !principal.permissions.includes(p))) {
      return edgeErrorJson(403, "forbidden", "cannot issue token exceeding caller scope");
    }

    const hours =
      typeof body.expires_in_hours === "number" && Number.isFinite(body.expires_in_hours)
        ? Math.min(8760, Math.max(1, Math.floor(body.expires_in_hours)))
        : null;
    const expiresAt = hours ? new Date(Date.now() + hours * 3600 * 1000).toISOString() : null;
    const bearerToken = randomToken("gx_tok_");
    const tokenHash = await edgeSha256Hex(bearerToken);
    const tokenId = `tok_${crypto.randomUUID().replace(/-/g, "").slice(0, 16)}`;
    const createdAt = new Date().toISOString();

    await env.DB.batch([
      env.DB.prepare(
        `INSERT INTO api_tokens (token_hash, token_id, tenant_id, account_id, role_id, label, scopes_override_json, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)`
      ).bind(
        tokenHash,
        tokenId,
        principal.tenantId,
        principal.accountId,
        roleId,
        label,
        overrideJson,
        expiresAt,
        createdAt
      ),
      env.DB.prepare(`INSERT INTO tenant_tokens (token_hash, tenant_id) VALUES (?1, ?2)`).bind(
        tokenHash,
        principal.tenantId
      ),
    ]);
    await recordAuthAudit(
      env,
      principal,
      "tokens:write",
      "api_token",
      tokenId,
      "allowed",
      `issued role=${roleId}`
    );

    return Response.json(
      {
        token_id: tokenId,
        tenant_id: principal.tenantId,
        account_id: principal.accountId,
        role_id: roleId,
        label,
        permissions: effective,
        bearer_token: bearerToken,
        expires_at: expiresAt,
        created_at: createdAt,
      },
      { status: 201 }
    );
  }

  return null;
}
