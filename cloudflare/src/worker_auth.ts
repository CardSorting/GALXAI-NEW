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
  GALXAI_MASTER_SECRET: string;
  GALXAI_INTERNAL_SECRET?: string;
  CF_AI_GATEWAY_ID: string;
  CLOUDFLARE_ACCOUNT_ID?: string;
  LOCAL_CONTAINER_URL?: string;
  GALXAI_CORS_ORIGINS?: string;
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

export function constantTimeEqual(a: string, b: string): boolean {
  const maxLen = Math.max(a.length, b.length, 32);
  let diff = a.length ^ b.length;
  for (let i = 0; i < maxLen; i++) {
    const ca = i < a.length ? a.charCodeAt(i) : 0;
    const cb = i < b.length ? b.charCodeAt(i) : 0;
    diff |= ca ^ cb;
  }
  return diff === 0;
}

export async function sha256Hex(input: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(input));
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

export async function authenticatePrincipal(
  request: Request,
  env: Env
): Promise<AuthPrincipal | null> {
  const auth = request.headers.get("authorization") ?? "";
  const token = auth.startsWith("Bearer ") ? auth.slice(7).trim() : "";
  if (!token) return null;

  const tokenHash = await sha256Hex(token);
  const cached = await env.TOKEN_CACHE.get(`principal:${tokenHash}`);
  if (cached) {
    if (cached === "__invalid__") return null;
    const parsed = safeJsonParse(cached) as Partial<AuthPrincipal>;
    if (parsed.tenantId && parsed.roleId && Array.isArray(parsed.permissions)) {
      return {
        tenantId: parsed.tenantId,
        accountId: parsed.accountId ?? null,
        roleId: parsed.roleId,
        permissions: parsed.permissions,
      };
    }
  }

  // 1. Role-scoped API token in D1 (`api_tokens` + active `tenants`/`accounts` + `role_permissions`)
  const scoped = await env.DB.prepare(
    `SELECT t.tenant_id, t.account_id, t.role_id, t.scopes_override_json
     FROM api_tokens t
     INNER JOIN tenants ten ON ten.tenant_id = t.tenant_id
     LEFT JOIN accounts a ON a.account_id = t.account_id
     WHERE t.token_hash = ?1
       AND t.revoked_at IS NULL
       AND (t.expires_at IS NULL OR datetime(t.expires_at) > datetime('now'))
       AND ten.status = 'active'
       AND (a.status IS NULL OR a.status = 'active')`
  )
    .bind(tokenHash)
    .first<{
      tenant_id: string;
      account_id: string | null;
      role_id: string;
      scopes_override_json: string | null;
    }>();

  if (scoped?.tenant_id) {
    let permissions: string[] = [];
    if (scoped.scopes_override_json) {
      const override = safeJsonParse(scoped.scopes_override_json);
      if (Array.isArray(override)) {
        permissions = override.filter((s): s is string => typeof s === "string");
      }
    } else {
      const permRows = await env.DB.prepare(
        `SELECT permission_id FROM role_permissions WHERE role_id = ?1`
      )
        .bind(scoped.role_id)
        .all<{ permission_id: string }>();
      permissions = (permRows.results ?? []).map((r) => r.permission_id);
    }
    const principal: AuthPrincipal = {
      tenantId: scoped.tenant_id,
      accountId: scoped.account_id,
      roleId: scoped.role_id,
      permissions,
    };
    await env.TOKEN_CACHE.put(`principal:${tokenHash}`, JSON.stringify(principal), {
      expirationTtl: 300,
    });
    return principal;
  }

  // 2. Legacy `tenant_tokens` fallback (maps to `tenant_owner` for active tenants)
  const legacy = await env.DB.prepare(
    `SELECT tt.tenant_id
     FROM tenant_tokens tt
     LEFT JOIN tenants ten ON ten.tenant_id = tt.tenant_id
     WHERE tt.token_hash = ?1
       AND (ten.status IS NULL OR ten.status = 'active')`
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
  if (pathname === "/v1/auth/me" || pathname === "/v1/auth/roles") return null;
  if (pathname === "/v1/auth/audit") return "audit:read";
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
  if (pathname === "/v1/cms/apps" || pathname.startsWith("/v1/cms/apps/")) {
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
    rest === "/admin" ||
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
