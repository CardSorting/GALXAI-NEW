// [LAYER: INFRASTRUCTURE]
// Cloudflare Workers + Durable Objects (SQLite + WebSocket Hibernation) + D1 + R2 + Queues + KV + Containers

export interface Env {
  DB: D1Database;
  ARTIFACTS: R2Bucket;
  TOKEN_CACHE: KVNamespace;
  DISPATCH_QUEUE: Queue<DispatchMessage>;
  STREAM_HUB: DurableObjectNamespace;
  SINGLE_FLIGHT: DurableObjectNamespace;
  GALXAI_CONTAINER: DurableObjectNamespace;
  GALXAI_MASTER_SECRET: string;
  GALXAI_INTERNAL_SECRET?: string;
  CF_AI_GATEWAY_ID: string;
  CLOUDFLARE_ACCOUNT_ID?: string;
}

interface DispatchMessage {
  tenant_id: string;
  run_id: string;
}

function constantTimeEqual(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) {
    diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  }
  return diff === 0;
}

function isTerminalRunEvent(event: string): boolean {
  return event === "run.completed" || event === "run.failed" || event === "run.unknown";
}

function safeJsonParse(raw: string): unknown {
  try {
    return JSON.parse(raw);
  } catch {
    return { raw };
  }
}

async function sha256Hex(input: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(input));
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

interface AuthPrincipal {
  tenantId: string;
  accountId: string | null;
  roleId: string;
  permissions: string[];
}

const LEGACY_OWNER_PERMISSIONS = [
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

async function authenticatePrincipal(request: Request, env: Env): Promise<AuthPrincipal | null> {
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

  // 1. Role-scoped API token in D1 (`api_tokens` + `role_permissions`)
  const scoped = await env.DB.prepare(
    `SELECT t.tenant_id, t.account_id, t.role_id, t.scopes_override_json
     FROM api_tokens t
     WHERE t.token_hash = ?1
       AND t.revoked_at IS NULL
       AND (t.expires_at IS NULL OR datetime(t.expires_at) > datetime('now'))`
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

  // 2. Legacy `tenant_tokens` fallback (maps to `tenant_owner` for backward compatibility)
  const legacy = await env.DB.prepare(`SELECT tenant_id FROM tenant_tokens WHERE token_hash = ?1`)
    .bind(tokenHash)
    .first<{ tenant_id: string }>();
  if (!legacy?.tenant_id) {
    await env.TOKEN_CACHE.put(`principal:${tokenHash}`, "__invalid__", { expirationTtl: 30 });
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

function requiredPermissionForRoute(method: string, pathname: string): string | null {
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
  return "runs:read";
}

async function recordAuthAudit(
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

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);

    if (url.pathname === "/healthz") {
      return Response.json({
        status: "ok",
        service: "galxai",
        runtime: "cloudflare-workers+heav3ns-micro",
      });
    }

    if (url.pathname === "/readyz") {
      await env.DB.prepare("SELECT 1").first();
      return Response.json({
        status: "ready",
        runtime: "cloudflare-workers+heav3ns-micro",
        d1: "ok",
        r2: "ok",
        ai_gateway: env.CF_AI_GATEWAY_ID,
      });
    }

    // Internal container -> StreamHubDO publish bridge (fail-closed, heartbeat throttled inside StreamHubDO)
    const streamPubMatch = url.pathname.match(/^\/internal\/stream\/([^/]+)\/([^/]+)\/publish$/);
    if (streamPubMatch && request.method === "POST") {
      if (!env.GALXAI_INTERNAL_SECRET) {
        return Response.json({ error: "internal_secret_not_configured" }, { status: 503 });
      }
      const provided = request.headers.get("x-galxai-internal-secret") ?? "";
      if (!constantTimeEqual(provided, env.GALXAI_INTERNAL_SECRET)) {
        return Response.json({ error: "unauthorized" }, { status: 401 });
      }
      const [, pubTenantId, pubRunId] = streamPubMatch;
      const hubId = env.STREAM_HUB.idFromName(`${pubTenantId}:${pubRunId}`);
      const pubUrl = new URL("http://do.internal/publish");
      pubUrl.searchParams.set("tenant_id", pubTenantId);
      pubUrl.searchParams.set("run_id", pubRunId);
      return env.STREAM_HUB.get(hubId).fetch(pubUrl.toString(), {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: request.body,
      });
    }

    const principal = await authenticatePrincipal(request, env);
    if (!principal && url.pathname.startsWith("/v1/")) {
      return Response.json({ error: "unauthorized" }, { status: 401 });
    }
    const tenantId = principal?.tenantId ?? null;

    if (principal && url.pathname.startsWith("/v1/")) {
      const needed = requiredPermissionForRoute(request.method, url.pathname);
      if (needed && !principal.permissions.includes(needed)) {
        await recordAuthAudit(
          env,
          principal,
          needed,
          "route",
          `${request.method} ${url.pathname}`,
          "denied",
          `role '${principal.roleId}' lacks permission '${needed}'`
        );
        return Response.json(
          { error: "forbidden", required_permission: needed, role: principal.roleId },
          { status: 403 }
        );
      }
    }

    // Native D1 + KV auth & RBAC introspection endpoints at the edge
    if (url.pathname === "/v1/auth/me" && request.method === "GET" && principal) {
      return Response.json({
        tenant_id: principal.tenantId,
        account_id: principal.accountId,
        role_id: principal.roleId,
        permissions: principal.permissions,
      });
    }

    if (url.pathname === "/v1/auth/roles" && request.method === "GET" && principal) {
      const rows = await env.DB.prepare(
        `SELECT r.role_id, r.description, GROUP_CONCAT(rp.permission_id) AS permissions_csv
         FROM roles r
         LEFT JOIN role_permissions rp ON rp.role_id = r.role_id
         GROUP BY r.role_id, r.description
         ORDER BY r.role_id ASC`
      ).all<{ role_id: string; description: string; permissions_csv: string | null }>();
      return Response.json(
        (rows.results ?? []).map((r) => ({
          role_id: r.role_id,
          description: r.description,
          permissions: r.permissions_csv ? r.permissions_csv.split(",").sort() : [],
        }))
      );
    }

    if (url.pathname === "/v1/auth/audit" && request.method === "GET" && principal) {
      const rows = await env.DB.prepare(
        `SELECT event_id, tenant_id, actor_account_id, actor_role_id, action, target_type, target_id, outcome, reason, created_at
         FROM auth_audit_log WHERE tenant_id = ?1 ORDER BY created_at DESC LIMIT 100`
      )
        .bind(principal.tenantId)
        .all();
      return Response.json(rows.results ?? []);
    }

    if (url.pathname === "/v1/auth/tokens/revoke" && request.method === "POST" && principal) {
      const body = (await request.json()) as { token_id?: string };
      if (!body.token_id) {
        return Response.json({ error: "token_id_required" }, { status: 400 });
      }
      const existing = await env.DB.prepare(
        `SELECT token_hash FROM api_tokens WHERE token_id = ?1 AND tenant_id = ?2 AND revoked_at IS NULL`
      )
        .bind(body.token_id, principal.tenantId)
        .first<{ token_hash: string }>();
      if (!existing) {
        return Response.json({ error: "token_not_found" }, { status: 404 });
      }
      await env.DB.prepare(
        `UPDATE api_tokens SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE token_id = ?1 AND tenant_id = ?2`
      )
        .bind(body.token_id, principal.tenantId)
        .run();
      await env.TOKEN_CACHE.delete(`principal:${existing.token_hash}`);
      await recordAuthAudit(
        env,
        principal,
        "tokens:write",
        "api_token",
        body.token_id,
        "allowed",
        "revoked_at_edge"
      );
      return Response.json({ status: "revoked", token_id: body.token_id });
    }

    // Native D1 read endpoints at the edge
    if (url.pathname === "/v1/shards" && request.method === "GET" && tenantId) {
      const rows = await env.DB.prepare(
        `SELECT shard_id, tenant_id, provider, max_concurrency, enabled, cooldown_until, updated_at
         FROM shards WHERE tenant_id = ?1 ORDER BY shard_id ASC`
      )
        .bind(tenantId)
        .all();
      return Response.json(rows.results ?? []);
    }

    if (url.pathname === "/v1/pools" && request.method === "GET" && tenantId) {
      const rows = await env.DB.prepare(
        `SELECT pool_id, tenant_id, name, selection_policy, max_pool_concurrency, shard_ids_json, updated_at
         FROM workload_pools WHERE tenant_id = ?1 ORDER BY pool_id ASC`
      )
        .bind(tenantId)
        .all();
      return Response.json(rows.results ?? []);
    }

    if (url.pathname === "/v1/usage" && request.method === "GET" && tenantId) {
      const rows = await env.DB.prepare(
        `SELECT attribution_id, tenant_id, run_id, pool_id, shard_id, provider, model, usage_json, recorded_at
         FROM attributions WHERE tenant_id = ?1 ORDER BY recorded_at DESC LIMIT 200`
      )
        .bind(tenantId)
        .all();
      return Response.json(rows.results ?? []);
    }

    if (url.pathname === "/v1/quotas" && request.method === "GET" && tenantId) {
      const windowDate = new Date().toISOString().slice(0, 10);
      const assignment = await env.DB.prepare(
        `SELECT a.tenant_id, a.tier_id, a.custom_max_shards, a.custom_daily_run_limit, a.custom_daily_token_limit,
                t.display_name, t.max_shards, t.max_concurrency_per_shard, t.daily_run_limit, t.daily_token_limit,
                t.monthly_token_limit, t.allow_agent_runtime, t.allow_selective_bypass
         FROM account_tier_assignments a
         JOIN inference_tiers t ON t.tier_id = a.tier_id
         WHERE a.tenant_id = ?1`
      )
        .bind(tenantId)
        .first<Record<string, unknown>>();
      const defaultTier = assignment
        ? assignment
        : await env.DB.prepare(`SELECT * FROM inference_tiers WHERE tier_id = 'standard'`).first<Record<string, unknown>>();
      const usage = await env.DB.prepare(
        `SELECT runs_used, tokens_used, updated_at FROM tenant_usage_counters
         WHERE tenant_id = ?1 AND window_date = ?2`
      )
        .bind(tenantId, windowDate)
        .first<{ runs_used: number; tokens_used: number; updated_at: string }>();
      const shardQuotas = await env.DB.prepare(
        `SELECT shard_id, window_date, daily_run_limit, daily_token_limit, runs_used, tokens_used, updated_at
         FROM shard_quotas WHERE tenant_id = ?1 ORDER BY shard_id ASC`
      )
        .bind(tenantId)
        .all();
      return Response.json({
        tenant_id: tenantId,
        window_date: windowDate,
        tier: defaultTier,
        usage: usage ?? { runs_used: 0, tokens_used: 0 },
        shard_quotas: shardQuotas.results ?? [],
      });
    }

    if (url.pathname === "/v1/quotas/tier" && request.method === "PUT" && tenantId) {
      const bodyText = await request.text();
      const parsed = JSON.parse(bodyText || "{}") as {
        tier?: string;
        max_shards_override?: number | null;
        daily_run_limit_override?: number | null;
        daily_token_limit_override?: number | null;
      };
      const tierId = (parsed.tier ?? "standard").toLowerCase();
      if (!["free", "standard", "pro", "enterprise"].includes(tierId)) {
        return Response.json({ error: "invalid_tier", message: "Unsupported inference tier" }, { status: 400 });
      }
      await env.DB.prepare(
        `INSERT INTO account_tier_assignments
         (tenant_id, account_id, tier_id, custom_max_shards, custom_daily_run_limit, custom_daily_token_limit)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(tenant_id) DO UPDATE SET
           account_id = COALESCE(excluded.account_id, account_tier_assignments.account_id),
           tier_id = excluded.tier_id,
           custom_max_shards = excluded.custom_max_shards,
           custom_daily_run_limit = excluded.custom_daily_run_limit,
           custom_daily_token_limit = excluded.custom_daily_token_limit,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`
      )
        .bind(
          tenantId,
          principal?.accountId ?? null,
          tierId,
          parsed.max_shards_override ?? null,
          parsed.daily_run_limit_override ?? null,
          parsed.daily_token_limit_override ?? null
        )
        .run();
      return Response.json({
        tenant_id: tenantId,
        tier: tierId,
        max_shards_override: parsed.max_shards_override ?? null,
        daily_run_limit_override: parsed.daily_run_limit_override ?? null,
        daily_token_limit_override: parsed.daily_token_limit_override ?? null,
      });
    }

    const shardQuotaMatch = url.pathname.match(/^\/v1\/shards\/([^/]+)\/quota$/);
    if (shardQuotaMatch && request.method === "PUT" && tenantId) {
      const shardId = decodeURIComponent(shardQuotaMatch[1]);
      const bodyText = await request.text();
      const parsed = JSON.parse(bodyText || "{}") as {
        daily_run_limit?: number | null;
        daily_token_limit?: number | null;
      };
      const windowDate = new Date().toISOString().slice(0, 10);
      await env.DB.prepare(
        `INSERT INTO shard_quotas (tenant_id, shard_id, window_date, daily_run_limit, daily_token_limit)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(tenant_id, shard_id) DO UPDATE SET
           daily_run_limit = excluded.daily_run_limit,
           daily_token_limit = excluded.daily_token_limit,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')`
      )
        .bind(
          tenantId,
          shardId,
          windowDate,
          parsed.daily_run_limit ?? null,
          parsed.daily_token_limit ?? null
        )
        .run();
      return Response.json({
        tenant_id: tenantId,
        shard_id: shardId,
        window_date: windowDate,
        daily_run_limit: parsed.daily_run_limit ?? null,
        daily_token_limit: parsed.daily_token_limit ?? null,
      });
    }

    if (url.pathname === "/v1/runs" && request.method === "GET" && tenantId) {
      const rows = await env.DB.prepare(
        `SELECT run_id, tenant_id, model, provider, status, created_at, completed_at
         FROM execution_runs WHERE tenant_id = ?1 ORDER BY created_at DESC LIMIT 100`
      )
        .bind(tenantId)
        .all();
      return Response.json(rows.results ?? []);
    }

    const runMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)$/);
    if (runMatch && request.method === "GET" && tenantId) {
      const row = await env.DB.prepare(
        `SELECT * FROM execution_runs WHERE run_id = ?1 AND tenant_id = ?2`
      )
        .bind(runMatch[1], tenantId)
        .first();
      return row ? Response.json(row) : Response.json({ error: "not_found" }, { status: 404 });
    }

    // Native R2 artifact read endpoints at the edge (immutable ETag + Cache-Control)
    const resultMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)\/result$/);
    if (resultMatch && request.method === "GET" && tenantId) {
      const obj = await env.ARTIFACTS.get(`tenants/${tenantId}/runs/${resultMatch[1]}/result.json`);
      if (!obj) return Response.json({ error: "artifact_not_found" }, { status: 404 });
      const headers: Record<string, string> = {
        "content-type": "application/json",
        "cache-control": "private, max-age=300, immutable",
      };
      if (obj.httpEtag) headers["etag"] = obj.httpEtag;
      return new Response(obj.body, { headers });
    }

    const manifestMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)\/manifest$/);
    if (manifestMatch && request.method === "GET" && tenantId) {
      const obj = await env.ARTIFACTS.get(`tenants/${tenantId}/runs/${manifestMatch[1]}/manifest.json`);
      if (!obj) return Response.json({ error: "artifact_not_found" }, { status: 404 });
      const headers: Record<string, string> = {
        "content-type": "application/json",
        "cache-control": "private, max-age=300, immutable",
      };
      if (obj.httpEtag) headers["etag"] = obj.httpEtag;
      return new Response(obj.body, { headers });
    }

    // Live SSE / WebSocket Hibernation stream via per-run StreamHubDO Durable Object
    const eventsMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)\/events$/);
    if (eventsMatch && request.method === "GET" && tenantId) {
      const runId = eventsMatch[1];
      const hubId = env.STREAM_HUB.idFromName(`${tenantId}:${runId}`);
      return env.STREAM_HUB.get(hubId).fetch(request);
    }

    const fwdHeaders = new Headers(request.headers);
    if (principal) {
      fwdHeaders.set("x-galxai-tenant-id", principal.tenantId);
      fwdHeaders.set("x-galxai-role-id", principal.roleId);
      if (principal.accountId) {
        fwdHeaders.set("x-galxai-account-id", principal.accountId);
      }
    }

    // Selective bypass + Single-flight edge coordination (Commission 15 selective capacity strategy)
    let edgePolicy = "direct";
    if (url.pathname === "/v1/runs" && request.method === "POST" && tenantId) {
      const windowDate = new Date().toISOString().slice(0, 10);
      const quotaRow = await env.DB.prepare(
        `SELECT
           COALESCE(a.custom_daily_run_limit, t.daily_run_limit) AS max_runs,
           COALESCE(a.custom_daily_token_limit, t.daily_token_limit) AS max_tokens,
           COALESCE(u.runs_used, 0) AS runs_used,
           COALESCE(u.tokens_used, 0) AS tokens_used
         FROM inference_tiers t
         LEFT JOIN account_tier_assignments a
           ON a.tenant_id = ?1 AND a.tier_id = t.tier_id
         LEFT JOIN tenant_usage_counters u
           ON u.tenant_id = ?1 AND u.window_date = ?2
         WHERE t.tier_id = COALESCE(
           (SELECT tier_id FROM account_tier_assignments WHERE tenant_id = ?1),
           'standard'
         )`
      )
        .bind(tenantId, windowDate)
        .first<{ max_runs: number; max_tokens: number; runs_used: number; tokens_used: number }>();

      if (quotaRow) {
        if (quotaRow.runs_used >= quotaRow.max_runs) {
          return Response.json(
            {
              error: "quota_exceeded",
              scope: "tenant_daily_runs",
              message: `Daily run quota (${quotaRow.max_runs}) exhausted for ${windowDate}`,
            },
            { status: 429 }
          );
        }
        if (quotaRow.tokens_used >= quotaRow.max_tokens) {
          return Response.json(
            {
              error: "quota_exceeded",
              scope: "tenant_daily_tokens",
              message: `Daily token quota (${quotaRow.max_tokens}) exhausted for ${windowDate}`,
            },
            { status: 429 }
          );
        }
      }

      const bypass = request.headers.get("x-galxai-bypass") === "true";
      const idemKey =
        request.headers.get("idempotency-key") ?? request.headers.get("x-galxai-single-flight");
      if (bypass || !idemKey) {
        edgePolicy = "selective-bypass";
      } else {
        const sfId = env.SINGLE_FLIGHT.idFromName(`${tenantId}:${idemKey}`);
        const sfResp = await env.SINGLE_FLIGHT.get(sfId).fetch("http://do.internal/join", {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ identity: `${tenantId}:${idemKey}` }),
        });
        const flight = (await sfResp.json()) as { role: string; run_id: string };
        if (flight.role === "follower") {
          const existingRun = await env.DB.prepare(
            `SELECT run_id, status FROM execution_runs
             WHERE tenant_id = ?1 AND (run_id = ?2 OR idempotency_key = ?3)
             LIMIT 1`
          )
            .bind(tenantId, flight.run_id, idemKey)
            .first<{ run_id: string; status: string }>();
          if (existingRun?.status === "Succeeded") {
            const cachedObj = await env.ARTIFACTS.get(
              `tenants/${tenantId}/runs/${existingRun.run_id}/result.json`
            );
            if (cachedObj) {
              return new Response(cachedObj.body, {
                status: 200,
                headers: {
                  "content-type": "application/json",
                  "x-galxai-policy": "edge-coalesced-hit",
                  "x-galxai-run-id": existingRun.run_id,
                },
              });
            }
          }
        }
        edgePolicy = flight.role === "follower" ? "single-flight-follower" : "single-flight-leader";
        fwdHeaders.set("x-galxai-flight-role", flight.role);
        fwdHeaders.set("x-galxai-flight-run-id", flight.run_id);
      }
    }
    fwdHeaders.set("x-galxai-policy", edgePolicy);

    // Route mutations and Tier 2 AgentEngine execution to Cloudflare Container
    const containerId = env.GALXAI_CONTAINER.idFromName(tenantId ?? "galxai-primary");
    return env.GALXAI_CONTAINER.get(containerId).fetch(
      new Request(request, { headers: fwdHeaders })
    );
  },

  async queue(batch: MessageBatch<DispatchMessage>, env: Env): Promise<void> {
    for (const msg of batch.messages) {
      const { tenant_id, run_id } = msg.body;
      const attemptId = `att_${crypto.randomUUID().replace(/-/g, "")}`;
      const claim = await env.DB.prepare(
        `UPDATE execution_runs
         SET status = 'Streaming', attempt_id = ?1, heartbeat_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE run_id = ?2 AND tenant_id = ?3 AND status IN ('Reserved', 'Dispatched') AND attempt_id IS NULL`
      )
        .bind(attemptId, run_id, tenant_id)
        .run();

      if ((claim.meta?.changes ?? 0) === 0) {
        msg.ack();
        continue;
      }

      const containerId = env.GALXAI_CONTAINER.idFromName(tenant_id);
      const containerStub = env.GALXAI_CONTAINER.get(containerId);
      const headers: Record<string, string> = { "content-type": "application/json" };
      if (env.GALXAI_INTERNAL_SECRET) {
        headers["x-galxai-internal-secret"] = env.GALXAI_INTERNAL_SECRET;
      }
      const execResp = await containerStub.fetch("http://container.internal/internal/execute", {
        method: "POST",
        headers,
        body: JSON.stringify({ tenant_id, run_id, attempt_id: attemptId }),
      });

      if (execResp.ok) {
        msg.ack();
      } else {
        msg.retry();
      }
    }
  },

  async scheduled(_event: ScheduledEvent, env: Env): Promise<void> {
    const pending = await env.DB.prepare(
      `SELECT entry_id, tenant_id, run_id FROM outbox_dispatch
       WHERE dispatched = 0 ORDER BY created_at ASC LIMIT 50`
    ).all<{ entry_id: string; tenant_id: string; run_id: string }>();

    for (const row of pending.results ?? []) {
      await env.DB.batch([
        env.DB.prepare(`UPDATE outbox_dispatch SET dispatched = 1 WHERE entry_id = ?1`).bind(
          row.entry_id
        ),
        env.DB.prepare(
          `UPDATE execution_runs SET status = 'Dispatched'
           WHERE run_id = ?1 AND status = 'Reserved'`
        ).bind(row.run_id),
      ]);
      await env.DISPATCH_QUEUE.send({ tenant_id: row.tenant_id, run_id: row.run_id });
    }

    await env.DB.prepare(
      `UPDATE execution_runs
       SET status = 'Unknown', error_message = 'worker heartbeat expired'
       WHERE status = 'Streaming'
         AND datetime(COALESCE(heartbeat_at, created_at)) < datetime('now', '-5 minutes')`
    ).run();
  },
};

export class StreamHubDO {
  private sseSubscribers = new Set<WritableStreamDefaultWriter<Uint8Array>>();
  private encoder = new TextEncoder();
  private lastHeartbeatMs = 0;

  constructor(private state: DurableObjectState, private env: Env) {
    this.state.storage.sql.exec(`
      CREATE TABLE IF NOT EXISTS events (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        event TEXT NOT NULL,
        data TEXT NOT NULL,
        created_at TEXT NOT NULL
      )
    `);
  }

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);
    if (request.method === "POST" && url.pathname.endsWith("/publish")) {
      const body = (await request.json()) as { event: string; data: unknown };
      const nowMs = Date.now();
      const pubTenantId = url.searchParams.get("tenant_id");
      const pubRunId = url.searchParams.get("run_id");
      if (
        pubTenantId &&
        pubRunId &&
        (body.event === "run.started" || nowMs - this.lastHeartbeatMs >= 15_000)
      ) {
        this.lastHeartbeatMs = nowMs;
        this.state.waitUntil(
          this.env.DB.prepare(
            `UPDATE execution_runs SET heartbeat_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE run_id = ?1 AND tenant_id = ?2 AND status = 'Streaming'`
          )
            .bind(pubRunId, pubTenantId)
            .run()
        );
      }
      const now = new Date().toISOString();
      const dataStr = JSON.stringify(body.data);
      const inserted = this.state.storage.sql
        .exec<{ id: number }>(
          `INSERT INTO events (event, data, created_at) VALUES (?1, ?2, ?3) RETURNING id`,
          body.event,
          dataStr,
          now
        )
        .one();
      const frameObj = { id: inserted.id, event: body.event, data: body.data, created_at: now };
      const sseFrame = this.encoder.encode(
        `id: ${inserted.id}\nevent: ${body.event}\ndata: ${JSON.stringify(frameObj)}\n\n`
      );
      const terminal = isTerminalRunEvent(body.event);
      for (const writer of this.sseSubscribers) {
        writer
          .write(sseFrame)
          .then(() => {
            if (terminal) {
              this.sseSubscribers.delete(writer);
              return writer.close().catch(() => {});
            }
          })
          .catch(() => this.sseSubscribers.delete(writer));
      }
      for (const ws of this.state.getWebSockets()) {
        try {
          ws.send(JSON.stringify(frameObj));
        } catch {
          ws.close(1011, "send_failed");
        }
      }
      return new Response("ok");
    }

    const lastEventId = Number(request.headers.get("last-event-id") ?? "0") || 0;
    const backlog = this.state.storage.sql
      .exec<{ id: number; event: string; data: string; created_at: string }>(
        `SELECT id, event, data, created_at FROM events WHERE id > ?1 ORDER BY id ASC`,
        lastEventId
      )
      .toArray();

    // WebSocket Hibernation upgrade path
    if (request.headers.get("upgrade")?.toLowerCase() === "websocket") {
      const pair = new WebSocketPair();
      const [client, server] = Object.values(pair);
      this.state.acceptWebSocket(server);
      for (const row of backlog) {
        server.send(
          JSON.stringify({
            id: row.id,
            event: row.event,
            data: JSON.parse(row.data),
            created_at: row.created_at,
          })
        );
      }
      return new Response(null, { status: 101, webSocket: client });
    }

    // Standard SSE stream with backlog replay
    const { readable, writable } = new TransformStream<Uint8Array, Uint8Array>();
    const writer = writable.getWriter();
    let sawTerminal = false;
    for (const row of backlog) {
      if (isTerminalRunEvent(row.event)) {
        sawTerminal = true;
      }
      const payload = JSON.stringify({
        id: row.id,
        event: row.event,
        data: safeJsonParse(row.data),
        created_at: row.created_at,
      });
      await writer.write(
        this.encoder.encode(`id: ${row.id}\nevent: ${row.event}\ndata: ${payload}\n\n`)
      );
    }
    if (sawTerminal) {
      await writer.close().catch(() => {});
    } else {
      this.sseSubscribers.add(writer);
      request.signal?.addEventListener("abort", () => {
        this.sseSubscribers.delete(writer);
        writer.close().catch(() => {});
      });
    }

    return new Response(readable, {
      headers: {
        "content-type": "text/event-stream",
        "cache-control": "no-cache",
        connection: "keep-alive",
      },
    });
  }

  async webSocketMessage(_ws: WebSocket, _message: string | ArrayBuffer): Promise<void> {}
  async webSocketClose(ws: WebSocket, code: number, reason: string): Promise<void> {
    ws.close(code, reason);
  }
}

export class SingleFlightDO {
  constructor(private state: DurableObjectState, _env: Env) {}

  async fetch(request: Request): Promise<Response> {
    const { identity } = (await request.json()) as { identity: string };
    const existing = await this.state.storage.get<{ run_id: string; expires_at: number }>(
      `flight:${identity}`
    );
    const now = Date.now();
    if (existing && existing.expires_at > now) {
      return Response.json({ role: "follower", run_id: existing.run_id });
    }
    const leaderRunId = `run_${crypto.randomUUID().replace(/-/g, "")}`;
    await this.state.storage.put(`flight:${identity}`, {
      run_id: leaderRunId,
      expires_at: now + 60_000,
    });
    return Response.json({ role: "leader", run_id: leaderRunId });
  }
}

export class GalxaiContainer {
  constructor(private state: DurableObjectState, private env: Env) {}

  async fetch(request: Request): Promise<Response> {
    // When deployed on Cloudflare Containers, forward to the container's port 8080 (`galxai serve --cloudflare`).
    const container = (this.state as unknown as { container?: { fetch: (r: Request) => Promise<Response> } }).container;
    if (container) {
      return container.fetch(request);
    }
    return Response.json(
      {
        error: "container_unavailable",
        ai_gateway: this.env.CF_AI_GATEWAY_ID,
        url: request.url,
      },
      { status: 503 }
    );
  }
}
