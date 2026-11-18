// [LAYER: INFRASTRUCTURE]
// Edge principal authentication, RBAC permission resolution, and public storefront exemptions.
import { safeJsonParse } from "./shared";

export interface Env {
  DB: D1Database;
  ARTIFACTS: R2Bucket;
  TOKEN_CACHE: KVNamespace;
  DISPATCH_QUEUE: Queue<DispatchMessage>;
  STREAM_HUB: DurableObjectNamespace;
  SINGLE_FLIGHT: DurableObjectNamespace;
  GALXAI_CONTAINER: DurableObjectNamespace;
  CMS_COORDINATION: DurableObjectNamespace;
  EMAIL?: SendEmailBinding;
  GALXAI_MASTER_SECRET: string;
  GALXAI_INTERNAL_SECRET?: string;
  CF_AI_GATEWAY_ID: string;
  CLOUDFLARE_ACCOUNT_ID?: string;
  LOCAL_CONTAINER_URL?: string;
  GALXAI_CORS_ORIGINS?: string;
  GALXAI_EMAIL_FROM?: string;
  GALXAI_EMAIL_FROM_NAME?: string;
  GALXAI_PUBLIC_BASE_URL?: string;
}

export interface DispatchMessage {
  tenant_id: string;
  run_id: string;
}

export interface AuthPrincipal {
  tenantId: string;
  accountId: string | null;
  roleId: string;
  permissions: string[];
}

export const LEGACY_OWNER_PERMISSIONS = [
  "accounts:read",
  "accounts:write",
  "members:read",
  "members:write",
  "tokens:read",
  "tokens:write",
  "shards:read",
  "shards:write",
  "pools:read",
  "pools:write",
  "runs:read",
  "runs:execute",
  "artifacts:read",
  "artifacts:write",
  "usage:read",
  "cache:read",
  "cache:write",
  "audit:read",
];

export async function constantTimeEqual(a: string, b: string): Promise<boolean> {
  const enc = new TextEncoder();
  const [da, db] = await Promise.all([
    crypto.subtle.digest("SHA-256", enc.encode(a)),
    crypto.subtle.digest("SHA-256", enc.encode(b)),
  ]);
  const ba = new Uint8Array(da);
  const bb = new Uint8Array(db);
  let diff = 0;
  for (let i = 0; i < ba.length; i++) {
    diff |= ba[i] ^ bb[i];
  }
  return diff === 0;
}

export async function edgeSha256Hex(input: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(input));
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

function clampCacheTtl(expiresAt: string | null): number {
  if (!expiresAt) return 300;
  const msRemaining = Date.parse(expiresAt) - Date.now();
  if (!Number.isFinite(msRemaining)) return 300;
  const secs = Math.floor(msRemaining / 1000);
  return Math.max(0, Math.min(300, secs));
}

export async function authenticatePrincipal(
  request: Request,
  env: Env
): Promise<AuthPrincipal | null> {
  const auth = request.headers.get("authorization") ?? "";
  const token = auth.startsWith("Bearer ") ? auth.slice(7).trim() : "";
  if (!token || token.startsWith("cusr_") || token.startsWith("cadm_")) {
    return null;
  }

  const tokenHash = await edgeSha256Hex(token);
  const cached = await env.TOKEN_CACHE.get(`principal:${tokenHash}`);
  if (cached) {
    if (cached === "__invalid__") return null;
    const parsed = safeJsonParse(cached) as Partial<AuthPrincipal>;
    if (parsed.tenantId && parsed.roleId && Array.isArray(parsed.permissions)) {
      let tenantActive = true;
      try {
        const tRow = await env.DB.prepare(
          `SELECT status, lifecycle_status FROM tenants WHERE tenant_id = ?1 LIMIT 1`
        )
          .bind(parsed.tenantId)
          .first<{ status?: string | null; lifecycle_status?: string | null }>();
        if (tRow) {
          const eff = (tRow.lifecycle_status ?? tRow.status ?? "active").toLowerCase();
          tenantActive = eff === "active" || eff === "restricted";
        }
      } catch {
        try {
          const tRow = await env.DB.prepare(
            `SELECT status FROM tenants WHERE tenant_id = ?1 LIMIT 1`
          )
            .bind(parsed.tenantId)
            .first<{ status?: string | null }>();
          if (tRow?.status) {
            const eff = tRow.status.toLowerCase();
            tenantActive = eff === "active" || eff === "restricted";
          }
        } catch {
          // Ignore when mock D1 omits tenants schema
        }
      }
      if (!tenantActive) {
        await env.TOKEN_CACHE.delete(`principal:${tokenHash}`);
        return null;
      }
      return {
        tenantId: parsed.tenantId,
        accountId: parsed.accountId ?? null,
        roleId: parsed.roleId,
        permissions: parsed.permissions,
      };
    }
  }

  // 1. Role-scoped API token in D1 (`api_tokens` + active `tenants`/`accounts`/`tenant_memberships`)
  const scoped = await env.DB.prepare(
    `SELECT t.tenant_id, t.account_id, t.role_id, t.scopes_override_json, t.expires_at
     FROM api_tokens t
     INNER JOIN tenants ten ON ten.tenant_id = t.tenant_id
     LEFT JOIN accounts a ON a.account_id = t.account_id
     WHERE t.token_hash = ?1
       AND t.revoked_at IS NULL
       AND (t.expires_at IS NULL OR datetime(t.expires_at) > datetime('now'))
       AND ten.status = 'active'
       AND (
         (t.account_id IS NULL AND t.role_id = 'tenant_owner')
         OR (
           a.status = 'active'
           AND EXISTS (
             SELECT 1 FROM tenant_memberships m
             WHERE m.tenant_id = t.tenant_id AND m.account_id = t.account_id AND m.status = 'active'
           )
         )
       )`
  )
    .bind(tokenHash)
    .first<{
      tenant_id: string;
      account_id: string | null;
      role_id: string;
      scopes_override_json: string | null;
      expires_at: string | null;
    }>();

  if (scoped?.tenant_id) {
    const ttl = clampCacheTtl(scoped.expires_at);
    if (ttl <= 0) return null;
    const permRows = await env.DB.prepare(
      `SELECT permission_id FROM role_permissions WHERE role_id = ?1`
    )
      .bind(scoped.role_id)
      .all<{ permission_id: string }>();
    let permissions = (permRows.results ?? []).map((r) => r.permission_id);
    if (scoped.scopes_override_json) {
      const override = safeJsonParse(scoped.scopes_override_json);
      if (Array.isArray(override)) {
        const allowed = new Set(override.filter((s): s is string => typeof s === "string"));
        permissions = permissions.filter((p) => allowed.has(p));
      }
    }
    const principal: AuthPrincipal = {
      tenantId: scoped.tenant_id,
      accountId: scoped.account_id,
      roleId: scoped.role_id,
      permissions,
    };
    if (ttl >= 60) {
      await env.TOKEN_CACHE.put(`principal:${tokenHash}`, JSON.stringify(principal), {
        expirationTtl: ttl,
      });
    }
    return principal;
  }

  // 1b. Active Edge Auth Session (`auth_sessions`)
  const session = await env.DB.prepare(
    `SELECT s.tenant_id, s.account_id, s.role_id, s.expires_at
     FROM auth_sessions s
     INNER JOIN tenants ten ON ten.tenant_id = s.tenant_id
     INNER JOIN accounts a ON a.account_id = s.account_id
     INNER JOIN tenant_memberships m ON m.tenant_id = s.tenant_id AND m.account_id = s.account_id
     WHERE s.token_hash = ?1
       AND s.revoked_at IS NULL
       AND datetime(s.expires_at) > datetime('now')
       AND ten.status = 'active'
       AND a.status = 'active'
       AND m.status = 'active'`
  )
    .bind(tokenHash)
    .first<{
      tenant_id: string;
      account_id: string;
      role_id: string;
      expires_at: string;
    }>();

  if (session?.tenant_id) {
    const ttl = clampCacheTtl(session.expires_at);
    if (ttl <= 0) return null;
    const permRows = await env.DB.prepare(
      `SELECT permission_id FROM role_permissions WHERE role_id = ?1`
    )
      .bind(session.role_id)
      .all<{ permission_id: string }>();
    const principal: AuthPrincipal = {
      tenantId: session.tenant_id,
      accountId: session.account_id,
      roleId: session.role_id,
      permissions: (permRows.results ?? []).map((r) => r.permission_id),
    };
    if (ttl >= 60) {
      await env.TOKEN_CACHE.put(`principal:${tokenHash}`, JSON.stringify(principal), {
        expirationTtl: ttl,
      });
    }
    return principal;
  }

  // 2. Legacy `tenant_tokens` fallback (never allowed if matching hash is in `api_tokens`)
  const legacy = await env.DB.prepare(
    `SELECT tt.tenant_id
     FROM tenant_tokens tt
     LEFT JOIN tenants ten ON ten.tenant_id = tt.tenant_id
     WHERE tt.token_hash = ?1
       AND (ten.status IS NULL OR ten.status = 'active')
       AND NOT EXISTS (SELECT 1 FROM api_tokens ap WHERE ap.token_hash = tt.token_hash)`
  )
    .bind(tokenHash)
    .first<{ tenant_id: string }>();
  if (!legacy?.tenant_id) {
    await env.TOKEN_CACHE.put(`principal:${tokenHash}`, "__invalid__", { expirationTtl: 60 });
    return null;
  }

  const principal: AuthPrincipal = {
    tenantId: legacy.tenant_id,
    accountId: null,
    roleId: "tenant_owner",
    permissions: LEGACY_OWNER_PERMISSIONS,
  };
  await env.TOKEN_CACHE.put(`principal:${tokenHash}`, JSON.stringify(principal), {
    expirationTtl: 300,
  });
  return principal;
}

export function requiredPermissionForRoute(method: string, pathname: string): string | null {
  if (pathname === "/v1/auth/me" || pathname === "/v1/auth/roles" || pathname === "/v1/auth/logout") {
    return null;
  }
  if (pathname === "/v1/auth/audit") return "audit:read";
  if (pathname === "/v1/auth/tokens") {
    return method === "GET" ? "tokens:read" : "tokens:write";
  }
  if (pathname === "/v1/auth/tokens/revoke") return "tokens:write";
  if (pathname === "/v1/shards") return method === "GET" ? "shards:read" : "shards:write";
  if (/^\/v1\/shards\/[^/]+\/quota$/.test(pathname)) return "shards:write";
  if (pathname === "/v1/pools") return method === "GET" ? "pools:read" : "pools:write";
  if (pathname === "/v1/runs") return method === "GET" ? "runs:read" : "runs:execute";
  if (/^\/v1\/runs\/[^/]+\/(result|manifest)$/.test(pathname)) return "artifacts:read";
  if (/^\/v1\/runs\/[^/]+(\/events)?$/.test(pathname)) return "runs:read";
  if (pathname === "/v1/usage") return "usage:read";
  if (pathname === "/v1/quotas") return "usage:read";
  if (pathname === "/v1/quotas/tier") return "accounts:write";
  if (pathname === "/v1/cache/invalidate") return "cache:write";
  if (pathname.startsWith("/v1/cache/")) return "cache:read";
  if (pathname === "/v1/compress") return "runs:execute";
  if (pathname.startsWith("/v1/cas")) {
    return method === "GET" || method === "HEAD" ? "artifacts:read" : "artifacts:write";
  }
  if (/^\/v1\/cms\/sites\/[^/]+\/auth\/owner-sso$/.test(pathname)) {
    return "accounts:write";
  }
  if (/^\/v1\/cms\/sites\/[^/]+\/admin$/.test(pathname)) {
    return "accounts:read";
  }
  if (pathname === "/v1/cms/themes/recommend") {
    return null;
  }
  if (pathname === "/v1/cms/themes" || pathname.startsWith("/v1/cms/themes/")) {
    return method === "GET" || method === "HEAD" ? "accounts:read" : "accounts:write";
  }
  if (/^\/v1\/cms\/apps\/[^/]+\/theme\/preview$/.test(pathname)) {
    return "accounts:read";
  }
  if (pathname === "/v1/cms/apps" || pathname.startsWith("/v1/cms/apps/")) {
    return method === "GET" || method === "HEAD" ? "accounts:read" : "accounts:write";
  }
  if (pathname.startsWith("/v1/isolation/")) {
    return method === "GET" || method === "HEAD" ? "accounts:read" : "accounts:write";
  }
  return method === "GET" || method === "HEAD" ? "runs:read" : "accounts:write";
}

/**
 * Storefront, portal, chat, and public CMS endpoints use either open visibility or
 * site-scoped portal bearer tokens (`cusr_` / `cadm_`) / payment webhook HMAC inside the container.
 * Control-plane `/v1/cms/apps*` and `/v1/cms/sites/:slug/auth/owner-sso` stay gated by GALXAI D1 tokens.
 */
export function isPublicCmsSiteRoute(pathname: string): boolean {
  if (/^\/v1\/cms\/resolve\/[^/]+$/.test(pathname)) return true;
  const match = pathname.match(/^\/v1\/cms\/sites\/[^/]+(\/.*)?$/);
  if (!match) return false;
  const rest = match[1] ?? "";
  if (rest === "" || rest === "/") return true;
  if (rest === "/auth/owner-sso") return false;
  return (
    rest === "/preview" ||
    rest === "/bio" ||
    rest === "/portal" ||
    rest === "/qr.svg" ||
    rest === "/contact.vcf" ||
    rest === "/feed.json" ||
    rest === "/sitemap.xml" ||
    rest === "/robots.txt" ||
    rest === "/atom.xml" ||
    rest === "/rss.xml" ||
    rest === "/llms.txt" ||
    rest === "/product-url/resolve" ||
    rest === "/search/products" ||
    rest.startsWith("/go/") ||
    rest.startsWith("/pages/") ||
    rest.startsWith("/assets/") ||
    rest.startsWith("/products/") ||
    rest.startsWith("/categories/") ||
    rest.startsWith("/chat/") ||
    rest.startsWith("/ops/") ||
    rest === "/auth/register" ||
    rest === "/auth/login" ||
    rest === "/auth/logout" ||
    rest === "/auth/me" ||
    rest === "/auth/password"
  );
}

/**
 * Method-aware public CMS route check covering storefront routes plus public theme
 * gallery browsing, standalone previews, clustering, and recommendations.
 */
export function isPublicCmsRequest(method: string, pathname: string): boolean {
  if (isPublicCmsSiteRoute(pathname)) return true;
  const isRead = method === "GET" || method === "HEAD";
  if (
    isRead &&
    pathname !== "/v1/cms/themes/favorites" &&
    !pathname.startsWith("/v1/cms/themes/favorites/") &&
    (pathname === "/v1/cms/themes" ||
      pathname === "/v1/cms/themes/clusters" ||
      pathname.startsWith("/v1/cms/themes/"))
  ) {
    return true;
  }
  return method === "POST" && pathname === "/v1/cms/themes/recommend";
}

export async function recordAuthAudit(
  env: Env,
  principal: AuthPrincipal,
  action: string,
  targetType: string,
  targetId: string | null,
  outcome: "allowed" | "denied",
  reason: string | null
): Promise<void> {
  const eventId = `aud_${crypto.randomUUID().replace(/-/g, "")}`;
  await env.DB.prepare(
    `INSERT INTO auth_audit_log (event_id, tenant_id, actor_account_id, actor_role_id, action, target_type, target_id, outcome, reason)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)`
  )
    .bind(
      eventId,
      principal.tenantId,
      principal.accountId,
      principal.roleId,
      action,
      targetType,
      targetId,
      outcome,
      reason
    )
    .run();
}
