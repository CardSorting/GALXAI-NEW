// [LAYER: INFRASTRUCTURE]
// Cloudflare Workers + Durable Objects (SQLite + WebSocket Hibernation) + D1 + R2 + Queues + KV + Containers
import {
  type AuthPrincipal,
  type DispatchMessage,
  type Env,
  authenticatePrincipal,
  constantTimeEqual,
  isPublicCmsSiteRoute,
  recordAuthAudit,
  requiredPermissionForRoute,
} from "./worker_auth";
import { safeJsonParse } from "./shared";

export type { Env };

function tryParseJsonObject(raw: string): Record<string, unknown> | null {
  try {
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === "object" && !Array.isArray(parsed)
      ? (parsed as Record<string, unknown>)
      : null;
  } catch {
    return null;
  }
}

function safePathSegment(raw: string): string | null {
  try {
    const decoded = decodeURIComponent(raw);
    if (!decoded || decoded.includes("/") || decoded.includes("..") || decoded.includes("\0")) {
      return null;
    }
    return decoded;
  } catch {
    return null;
  }
}

function resolveAllowedCorsOrigin(origin: string | null, env: Env): string | null {
  if (!origin) return null;
  const configured =
    env.GALXAI_CORS_ORIGINS ??
    (env.LOCAL_CONTAINER_URL ? "http://localhost:5173,http://127.0.0.1:5173" : "");
  const entries = configured
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  if (entries.includes("*")) return "*";
  if (entries.includes(origin)) return origin;
  return null;
}

function applyCorsHeaders(resp: Response, allowOrigin: string | null): Response {
  if (!allowOrigin) return resp;
  const headers = new Headers(resp.headers);
  headers.set("access-control-allow-origin", allowOrigin);
  headers.set("vary", "Origin");
  return new Response(resp.body, {
    status: resp.status,
    statusText: resp.statusText,
    headers,
  });
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const origin = request.headers.get("origin");
    const allowOrigin = resolveAllowedCorsOrigin(origin, env);
    if (request.method === "OPTIONS" && origin) {
      const headers: Record<string, string> = {};
      if (allowOrigin) {
        headers["access-control-allow-origin"] = allowOrigin;
        headers["access-control-allow-methods"] = "GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS";
        headers["access-control-allow-headers"] =
          "Authorization, Content-Type, Idempotency-Key, Last-Event-ID, X-GALXAI-Internal-Secret, X-GALXAI-Bypass, X-GALXAI-Single-Flight, X-Portal-Token, X-Cart-Token, X-Visitor-Token, X-Content-Sha256, X-Sha256, Digest";
        headers["access-control-max-age"] = "86400";
        headers["vary"] = "Origin";
      }
      return new Response(null, { status: 204, headers });
    }
    const resp = await this.handleFetch(request, env);
    return applyCorsHeaders(resp, allowOrigin);
  },

  async handleFetch(request: Request, env: Env): Promise<Response> {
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

    // Internal container -> CmsCoordinationDO linearizable state/CAS/lease bridge (replaces Redis in Cloudflare production)
    const coordMatch = url.pathname.match(/^\/internal\/coordination\/([^/]+)(\/.*)$/);
    if (coordMatch) {
      if (!env.GALXAI_INTERNAL_SECRET) {
        return Response.json({ error: "internal_secret_not_configured" }, { status: 503 });
      }
      const provided = request.headers.get("x-galxai-internal-secret") ?? "";
      if (!constantTimeEqual(provided, env.GALXAI_INTERNAL_SECRET)) {
        return Response.json({ error: "unauthorized" }, { status: 401 });
      }
      const [, namespace, subPath] = coordMatch;
      const doId = env.CMS_COORDINATION.idFromName(decodeURIComponent(namespace));
      const doUrl = new URL(`http://do.internal${subPath}${url.search}`);
      const hasBody = request.method !== "GET" && request.method !== "HEAD";
      return env.CMS_COORDINATION.get(doId).fetch(doUrl.toString(), {
        method: request.method,
        headers: {
          "content-type": request.headers.get("content-type") ?? "application/json",
          ...(request.headers.get("upgrade") ? { upgrade: request.headers.get("upgrade")! } : {}),
        },
        body: hasBody ? request.body : undefined,
      });
    }

    if (url.pathname.startsWith("/internal/")) {
      return Response.json({ error: "forbidden", detail: "external access to /internal/* blocked" }, { status: 403 });
    }

    const isPublicCms = isPublicCmsSiteRoute(url.pathname);
    const principal = await authenticatePrincipal(request, env);
    if (!principal && !isPublicCms && url.pathname.startsWith("/v1/")) {
      return Response.json({ error: "unauthorized" }, { status: 401 });
    }
    const tenantId = principal?.tenantId ?? null;

    if (principal && !isPublicCms && url.pathname.startsWith("/v1/")) {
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
      const body = tryParseJsonObject(await request.text()) as { token_id?: string } | null;
      if (!body || typeof body.token_id !== "string" || !body.token_id.trim()) {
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

    const useEdgeControlPlane = !env.LOCAL_CONTAINER_URL;

    // Native D1 read endpoints at the edge (skipped in local-container proxy mode so local Rust state is authoritative)
    if (useEdgeControlPlane && url.pathname === "/v1/shards" && request.method === "GET" && tenantId) {
      const rows = await env.DB.prepare(
        `SELECT shard_id, tenant_id, provider, max_concurrency, capabilities_json, enabled, cooldown_until, updated_at
         FROM shards WHERE tenant_id = ?1 ORDER BY shard_id ASC`
      )
        .bind(tenantId)
        .all<{
          shard_id: string;
          tenant_id: string;
          provider: string;
          max_concurrency: number;
          capabilities_json: string | null;
          enabled: number;
          cooldown_until: string | null;
          updated_at: string;
        }>();
      const nowMs = Date.now();
      return Response.json(
        (rows.results ?? []).map((r) => {
          const modelEvidence = safeJsonParse(r.capabilities_json ?? "{}") ?? {};
          const cooldownActive = r.cooldown_until ? Date.parse(r.cooldown_until) > nowMs : false;
          const availability = !r.enabled ? "revoked" : cooldownActive ? "cooldown" : "eligible";
          return {
            shard_id: r.shard_id,
            tenant_id: r.tenant_id,
            provider: r.provider,
            max_concurrency: r.max_concurrency,
            model_evidence: modelEvidence,
            availability,
            healthy: Boolean(r.enabled) && !cooldownActive,
            active_leases: [],
            cooldown_until: r.cooldown_until,
            updated_at: r.updated_at,
          };
        })
      );
    }

    if (useEdgeControlPlane && url.pathname === "/v1/pools" && request.method === "GET" && tenantId) {
      const rows = await env.DB.prepare(
        `SELECT pool_id, tenant_id, name, selection_policy, required_capabilities_json, supported_models_json, max_pool_concurrency, shard_ids_json, updated_at
         FROM workload_pools WHERE tenant_id = ?1 ORDER BY pool_id ASC`
      )
        .bind(tenantId)
        .all<{
          pool_id: string;
          tenant_id: string;
          name: string;
          selection_policy: string;
          required_capabilities_json: string | null;
          supported_models_json: string | null;
          max_pool_concurrency: number;
          shard_ids_json: string;
          updated_at: string;
        }>();
      return Response.json(
        (rows.results ?? []).map((r) => ({
          pool_id: r.pool_id,
          tenant_id: r.tenant_id,
          name: r.name,
          policy: safeJsonParse(r.selection_policy) ?? r.selection_policy,
          required_capabilities: safeJsonParse(r.required_capabilities_json ?? "[]") ?? [],
          supported_models: safeJsonParse(r.supported_models_json ?? "[]") ?? [],
          max_pool_concurrency: r.max_pool_concurrency,
          shard_ids: safeJsonParse(r.shard_ids_json) ?? [],
          updated_at: r.updated_at,
        }))
      );
    }

    if (useEdgeControlPlane && url.pathname === "/v1/usage" && request.method === "GET" && tenantId) {
      const rows = await env.DB.prepare(
        `SELECT attribution_id, tenant_id, run_id, pool_id, shard_id, provider, model, usage_json, recorded_at
         FROM attributions WHERE tenant_id = ?1 ORDER BY recorded_at DESC LIMIT 200`
      )
        .bind(tenantId)
        .all<{
          attribution_id: string;
          tenant_id: string;
          run_id: string;
          pool_id: string;
          shard_id: string;
          provider: string;
          model: string;
          usage_json: string;
          recorded_at: string;
        }>();
      return Response.json(
        (rows.results ?? []).map((r) => {
          const parsedUsage = (safeJsonParse(r.usage_json) ?? {}) as {
            prompt_tokens?: number;
            completion_tokens?: number;
            total_tokens?: number;
          };
          return {
            attribution_id: r.attribution_id,
            tenant_id: r.tenant_id,
            run_id: r.run_id,
            pool_id: r.pool_id,
            shard_id: r.shard_id,
            provider: r.provider,
            model: r.model,
            usage: {
              prompt_tokens: parsedUsage.prompt_tokens ?? 0,
              completion_tokens: parsedUsage.completion_tokens ?? 0,
              total_tokens: parsedUsage.total_tokens ?? 0,
            },
            recorded_at: r.recorded_at,
          };
        })
      );
    }

    if (useEdgeControlPlane && url.pathname === "/v1/quotas" && request.method === "GET" && tenantId) {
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

    if (useEdgeControlPlane && url.pathname === "/v1/quotas/tier" && request.method === "PUT" && tenantId) {
      const bodyText = await request.text();
      const parsed = tryParseJsonObject(bodyText || "{}") as {
        tier?: string;
        max_shards_override?: number | null;
        daily_run_limit_override?: number | null;
        daily_token_limit_override?: number | null;
      } | null;
      if (!parsed) {
        return Response.json({ error: "bad_request", detail: "invalid JSON body" }, { status: 400 });
      }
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
      await env.DB.prepare(`UPDATE tenants SET plan_tier = ?1 WHERE tenant_id = ?2`)
        .bind(tierId, tenantId)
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
    if (useEdgeControlPlane && shardQuotaMatch && request.method === "PUT" && tenantId) {
      const shardId = safePathSegment(shardQuotaMatch[1]);
      if (!shardId) {
        return Response.json({ error: "bad_request", detail: "invalid shard_id" }, { status: 400 });
      }
      const ownedShard = await env.DB.prepare(
        `SELECT shard_id FROM shards WHERE shard_id = ?1 AND tenant_id = ?2 LIMIT 1`
      )
        .bind(shardId, tenantId)
        .first<{ shard_id: string }>();
      if (!ownedShard) {
        return Response.json(
          { error: "not_found", detail: `shard '${shardId}' not found for tenant` },
          { status: 404 }
        );
      }
      const bodyText = await request.text();
      const parsed = tryParseJsonObject(bodyText || "{}") as {
        daily_run_limit?: number | null;
        daily_token_limit?: number | null;
      } | null;
      if (!parsed) {
        return Response.json({ error: "bad_request", detail: "invalid JSON body" }, { status: 400 });
      }
      const windowDate = new Date().toISOString().slice(0, 10);
      await env.DB.prepare(
        `INSERT INTO shard_quotas (tenant_id, shard_id, window_date, daily_run_limit, daily_token_limit)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(tenant_id, shard_id) DO UPDATE SET
           daily_run_limit = excluded.daily_run_limit,
           daily_token_limit = excluded.daily_token_limit,
           runs_used = CASE WHEN shard_quotas.window_date = excluded.window_date THEN shard_quotas.runs_used ELSE 0 END,
           tokens_used = CASE WHEN shard_quotas.window_date = excluded.window_date THEN shard_quotas.tokens_used ELSE 0 END,
           window_date = excluded.window_date,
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

    if (useEdgeControlPlane && url.pathname === "/v1/runs" && request.method === "GET" && tenantId) {
      const rows = await env.DB.prepare(
        `SELECT run_id, tenant_id, model, provider, status, created_at, completed_at
         FROM execution_runs WHERE tenant_id = ?1 ORDER BY created_at DESC LIMIT 100`
      )
        .bind(tenantId)
        .all();
      return Response.json(rows.results ?? []);
    }

    const runMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)$/);
    if (useEdgeControlPlane && runMatch && request.method === "GET" && tenantId) {
      const row = await env.DB.prepare(
        `SELECT * FROM execution_runs WHERE run_id = ?1 AND tenant_id = ?2`
      )
        .bind(runMatch[1], tenantId)
        .first();
      return row ? Response.json(row) : Response.json({ error: "not_found" }, { status: 404 });
    }

    // Native R2 artifact read endpoints at the edge (immutable ETag + Cache-Control)
    const resultMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)\/result$/);
    if (useEdgeControlPlane && resultMatch && request.method === "GET" && tenantId) {
      const runId = safePathSegment(resultMatch[1]);
      if (!runId) return Response.json({ error: "bad_request" }, { status: 400 });
      const obj = await env.ARTIFACTS.get(`tenants/${tenantId}/runs/${runId}/result.json`);
      if (!obj) return Response.json({ error: "artifact_not_found" }, { status: 404 });
      const headers: Record<string, string> = {
        "content-type": "application/json",
        "cache-control": "private, max-age=300, immutable",
      };
      if (obj.httpEtag) headers["etag"] = obj.httpEtag;
      return new Response(obj.body, { headers });
    }

    const manifestMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)\/manifest$/);
    if (useEdgeControlPlane && manifestMatch && request.method === "GET" && tenantId) {
      const runId = safePathSegment(manifestMatch[1]);
      if (!runId) return Response.json({ error: "bad_request" }, { status: 400 });
      const obj = await env.ARTIFACTS.get(`tenants/${tenantId}/runs/${runId}/manifest.json`);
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
    if (useEdgeControlPlane && eventsMatch && request.method === "GET" && tenantId) {
      const runId = eventsMatch[1];
      const hubId = env.STREAM_HUB.idFromName(`${tenantId}:${runId}`);
      return env.STREAM_HUB.get(hubId).fetch(request);
    }

    const fwdHeaders = new Headers(request.headers);
    for (const h of [
      "x-galxai-tenant-id",
      "x-galxai-role-id",
      "x-galxai-account-id",
      "x-galxai-internal-secret",
      "x-galxai-flight-role",
      "x-galxai-flight-run-id",
    ]) {
      fwdHeaders.delete(h);
    }
    if (principal) {
      fwdHeaders.set("x-galxai-tenant-id", principal.tenantId);
      fwdHeaders.set("x-galxai-role-id", principal.roleId);
      if (principal.accountId) {
        fwdHeaders.set("x-galxai-account-id", principal.accountId);
      }
      if (env.GALXAI_INTERNAL_SECRET) {
        fwdHeaders.set("x-galxai-internal-secret", env.GALXAI_INTERNAL_SECRET);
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
          if (existingRun?.status?.toUpperCase() === "SUCCEEDED") {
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
         SET status = 'STREAMING', attempt_id = ?1, heartbeat_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE run_id = ?2 AND tenant_id = ?3 AND UPPER(status) IN ('RESERVED', 'DISPATCHED') AND attempt_id IS NULL`
      )
        .bind(attemptId, run_id, tenant_id)
        .run();

      if ((claim.meta?.changes ?? 0) === 0) {
        const existing = await env.DB.prepare(
          `SELECT status FROM execution_runs WHERE run_id = ?1 AND tenant_id = ?2 LIMIT 1`
        )
          .bind(run_id, tenant_id)
          .first<{ status: string }>();
        const attempts = (msg as unknown as { attempts?: number }).attempts ?? 1;
        if (!existing && attempts < 4) {
          (msg as unknown as { retry: (opts?: { delaySeconds?: number }) => void }).retry({
            delaySeconds: 2,
          });
        } else {
          msg.ack();
        }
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
          `UPDATE execution_runs SET status = 'DISPATCHED'
           WHERE run_id = ?1 AND UPPER(status) = 'RESERVED'`
        ).bind(row.run_id),
      ]);
      await env.DISPATCH_QUEUE.send({ tenant_id: row.tenant_id, run_id: row.run_id });
    }

    await env.DB.prepare(
      `UPDATE execution_runs
       SET status = 'UNKNOWN', error_message = 'worker heartbeat expired'
       WHERE UPPER(status) = 'STREAMING'
         AND datetime(COALESCE(heartbeat_at, created_at)) < datetime('now', '-7 minutes')`
    ).run();

    // Sweep expired CMS inventory stock reservations across active tenants
    try {
      const headers = new Headers();
      if (env.GALXAI_INTERNAL_SECRET) {
        headers.set("x-galxai-internal-secret", env.GALXAI_INTERNAL_SECRET);
      }
      const containerId = env.GALXAI_CONTAINER.idFromName("galxai-primary");
      await env.GALXAI_CONTAINER.get(containerId).fetch(
        "http://container.internal/internal/cms/ops/expire-reservations",
        { method: "POST", headers }
      );
    } catch {
      // Best-effort sweep on cron tick; container cold-start or idle skip does not fail outbox cron
    }
  },
};


export {
  CmsCoordinationDO,
  GalxaiContainer,
  SingleFlightDO,
  StreamHubDO,
} from "./durable_objects";
