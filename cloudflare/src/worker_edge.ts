// [LAYER: INFRASTRUCTURE]
// Extracted Edge D1/R2 control-plane routes, quota management, and artifact/stream guards for worker.ts.
import {
  type AuthPrincipal,
  type Env,
  recordAuthAudit,
} from "./worker_auth";
import { handleAuthedEdgeTokenRoutes } from "./worker_auth_routes";
import { edgeErrorJson, safeJsonParse, tryParseJsonObject } from "./shared";

export { edgeErrorJson, tryParseJsonObject };

export function safePathSegment(raw: string): string | null {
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

async function resolveEffectiveTierRow(
  env: Env,
  tenantId: string
): Promise<{
  tier_id: string;
  custom_max_shards: number | null;
  custom_daily_run_limit: number | null;
  custom_daily_token_limit: number | null;
  max_shards: number;
  max_concurrency_per_shard: number;
  daily_run_limit: number;
  daily_token_limit: number;
  monthly_token_limit: number;
  allow_agent_runtime: number;
  allow_selective_bypass: number;
} | null> {
  return env.DB.prepare(
    `SELECT t.tier_id, a.custom_max_shards, a.custom_daily_run_limit, a.custom_daily_token_limit,
            t.max_shards, t.max_concurrency_per_shard, t.daily_run_limit, t.daily_token_limit,
            t.monthly_token_limit, t.allow_agent_runtime, t.allow_selective_bypass
     FROM inference_tiers t
     LEFT JOIN tenants ten ON ten.tenant_id = ?1
     LEFT JOIN account_tier_assignments a ON a.tenant_id = ?1 AND a.tier_id = t.tier_id
     WHERE t.tier_id = COALESCE(
       (SELECT tier_id FROM account_tier_assignments WHERE tenant_id = ?1),
       ten.plan_tier,
       'standard'
     )`
  )
    .bind(tenantId)
    .first();
}

async function authorizeRunAccess(
  env: Env,
  tenantId: string,
  runId: string
): Promise<{ status: string } | Response> {
  const row = await env.DB.prepare(
    `SELECT run_id, tenant_id, status FROM execution_runs WHERE run_id = ?1 LIMIT 1`
  )
    .bind(runId)
    .first<{ run_id: string; tenant_id: string; status: string }>();
  if (!row) {
    return edgeErrorJson(404, "not_found", `run '${runId}' not found`);
  }
  if (row.tenant_id !== tenantId) {
    return edgeErrorJson(403, "cross_tenant_forbidden", "resource belongs to another tenant");
  }
  return { status: row.status };
}

export async function handleEdgeAuthAndControlRoutes(
  request: Request,
  url: URL,
  env: Env,
  principal: AuthPrincipal,
  useEdgeControlPlane: boolean,
  fwdHeaders: Headers
): Promise<Response | null> {
  const tenantId = principal.tenantId;

  if (url.pathname === "/v1/auth/me" && request.method === "GET") {
    return Response.json({
      tenant_id: principal.tenantId,
      account_id: principal.accountId,
      role_id: principal.roleId,
      permissions: principal.permissions,
    });
  }

  if (url.pathname === "/v1/auth/roles" && request.method === "GET") {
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

  if (url.pathname === "/v1/auth/audit" && request.method === "GET") {
    const rows = await env.DB.prepare(
      `SELECT event_id, tenant_id, actor_account_id, actor_role_id, action, target_type, target_id, outcome, reason, created_at
       FROM auth_audit_log WHERE tenant_id = ?1 ORDER BY created_at DESC LIMIT 100`
    )
      .bind(tenantId)
      .all();
    return Response.json(rows.results ?? []);
  }

  if (url.pathname === "/v1/auth/tokens/revoke" && request.method === "POST") {
    const body = tryParseJsonObject(await request.text()) as { token_id?: string } | null;
    if (!body || typeof body.token_id !== "string" || !body.token_id.trim()) {
      return edgeErrorJson(400, "bad_request", "token_id is required");
    }
    const existing = await env.DB.prepare(
      `SELECT token_hash FROM api_tokens WHERE token_id = ?1 AND tenant_id = ?2 AND revoked_at IS NULL`
    )
      .bind(body.token_id, tenantId)
      .first<{ token_hash: string }>();
    if (!existing) {
      return edgeErrorJson(404, "not_found", "API token not found or already revoked");
    }
    await env.DB.batch([
      env.DB.prepare(
        `UPDATE api_tokens SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE token_id = ?1 AND tenant_id = ?2`
      ).bind(body.token_id, tenantId),
      env.DB.prepare(
        `DELETE FROM tenant_tokens WHERE token_hash = ?1 AND tenant_id = ?2`
      ).bind(existing.token_hash, tenantId),
    ]);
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

  const tokenRouteResp = await handleAuthedEdgeTokenRoutes(request, url, env, principal);
  if (tokenRouteResp) return tokenRouteResp;

  if (!useEdgeControlPlane) {
    return null;
  }

  if (url.pathname === "/v1/shards" && request.method === "GET") {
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

  if (url.pathname === "/v1/pools" && request.method === "GET") {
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

  if (url.pathname === "/v1/usage" && request.method === "GET") {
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

  if (url.pathname === "/v1/quotas" && request.method === "GET") {
    const windowDate = new Date().toISOString().slice(0, 10);
    const tierRow = await resolveEffectiveTierRow(env, tenantId);
    const usage = await env.DB.prepare(
      `SELECT runs_used, tokens_used FROM tenant_usage_counters
       WHERE tenant_id = ?1 AND window_date = ?2`
    )
      .bind(tenantId, windowDate)
      .first<{ runs_used: number; tokens_used: number }>();
    const activeRow = await env.DB.prepare(
      `SELECT COUNT(*) AS cnt FROM shards WHERE tenant_id = ?1 AND enabled != 0`
    )
      .bind(tenantId)
      .first<{ cnt: number }>();
    const shardQuotas = await env.DB.prepare(
      `SELECT tenant_id, shard_id, window_date, daily_run_limit, daily_token_limit, runs_used, tokens_used
       FROM shard_quotas WHERE tenant_id = ?1 ORDER BY shard_id ASC`
    )
      .bind(tenantId)
      .all();
    const tierKind = tierRow?.tier_id ?? "standard";
    return Response.json({
      tenant_id: tenantId,
      tier: tierKind,
      policy: tierRow
        ? {
            tier: tierKind,
            max_shards: tierRow.custom_max_shards ?? tierRow.max_shards,
            max_concurrency_per_shard: tierRow.max_concurrency_per_shard,
            daily_run_limit: tierRow.custom_daily_run_limit ?? tierRow.daily_run_limit,
            daily_token_limit: tierRow.custom_daily_token_limit ?? tierRow.daily_token_limit,
            monthly_token_limit: tierRow.monthly_token_limit,
            allow_agent_runtime: Boolean(tierRow.allow_agent_runtime),
            allow_selective_bypass: Boolean(tierRow.allow_selective_bypass),
          }
        : null,
      window_date: windowDate,
      usage: {
        active_shards: activeRow?.cnt ?? 0,
        runs_used: usage?.runs_used ?? 0,
        tokens_used: usage?.tokens_used ?? 0,
      },
      shard_quotas: shardQuotas.results ?? [],
    });
  }

  if (url.pathname === "/v1/quotas/tier" && request.method === "PUT") {
    const bodyText = await request.text();
    const parsed = tryParseJsonObject(bodyText || "{}") as {
      tier?: string;
      max_shards_override?: number | null;
      daily_run_limit_override?: number | null;
      daily_token_limit_override?: number | null;
    } | null;
    if (!parsed) {
      return edgeErrorJson(400, "bad_request", "invalid JSON body");
    }
    const tierId = (parsed.tier ?? "standard").toLowerCase();
    if (!["free", "standard", "pro", "enterprise"].includes(tierId)) {
      return edgeErrorJson(400, "bad_request", "Unsupported inference tier");
    }
    const parsePositiveOptInt = (v: unknown, field: string): number | null | Response => {
      if (v === undefined || v === null) return null;
      if (typeof v !== "number" || !Number.isInteger(v) || v <= 0) {
        return edgeErrorJson(400, "bad_request", `${field} must be a positive integer`);
      }
      return v;
    };
    const maxShardsOv = parsePositiveOptInt(parsed.max_shards_override, "max_shards_override");
    if (maxShardsOv instanceof Response) return maxShardsOv;
    const dailyRunOv = parsePositiveOptInt(
      parsed.daily_run_limit_override,
      "daily_run_limit_override"
    );
    if (dailyRunOv instanceof Response) return dailyRunOv;
    const dailyTokenOv = parsePositiveOptInt(
      parsed.daily_token_limit_override,
      "daily_token_limit_override"
    );
    if (dailyTokenOv instanceof Response) return dailyTokenOv;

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
        principal.accountId ?? null,
        tierId,
        maxShardsOv,
        dailyRunOv,
        dailyTokenOv
      )
      .run();
    await env.DB.prepare(`UPDATE tenants SET plan_tier = ?1 WHERE tenant_id = ?2`)
      .bind(tierId, tenantId)
      .run();
    try {
      const containerId = env.GALXAI_CONTAINER.idFromName("galxai-primary");
      const syncResp = await env.GALXAI_CONTAINER.get(containerId).fetch(
        new Request(url.toString(), { method: "PUT", headers: fwdHeaders, body: bodyText })
      );
      if (syncResp.status !== 503) return syncResp;
    } catch {
      // Container cold/offline fallback returns edge D1 mutation response
    }
    return Response.json({
      tenant_id: tenantId,
      tier: tierId,
      max_shards_override: maxShardsOv,
      daily_run_limit_override: dailyRunOv,
      daily_token_limit_override: dailyTokenOv,
    });
  }

  const shardQuotaMatch = url.pathname.match(/^\/v1\/shards\/([^/]+)\/quota$/);
  if (shardQuotaMatch && request.method === "PUT") {
    const shardId = safePathSegment(shardQuotaMatch[1]);
    if (!shardId) {
      return edgeErrorJson(400, "bad_request", "invalid shard_id");
    }
    const ownedShard = await env.DB.prepare(
      `SELECT shard_id FROM shards WHERE shard_id = ?1 AND tenant_id = ?2 LIMIT 1`
    )
      .bind(shardId, tenantId)
      .first<{ shard_id: string }>();
    if (!ownedShard) {
      return edgeErrorJson(404, "not_found", `shard '${shardId}' not found for tenant`);
    }
    const bodyText = await request.text();
    const parsed = tryParseJsonObject(bodyText || "{}") as {
      daily_run_limit?: number | null;
      daily_token_limit?: number | null;
    } | null;
    if (!parsed) {
      return edgeErrorJson(400, "bad_request", "invalid JSON body");
    }
    for (const [k, v] of [
      ["daily_run_limit", parsed.daily_run_limit],
      ["daily_token_limit", parsed.daily_token_limit],
    ] as const) {
      if (v !== undefined && v !== null && (typeof v !== "number" || !Number.isInteger(v) || v <= 0)) {
        return edgeErrorJson(400, "bad_request", `${k} must be a positive integer`);
      }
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
    try {
      const containerId = env.GALXAI_CONTAINER.idFromName("galxai-primary");
      const syncResp = await env.GALXAI_CONTAINER.get(containerId).fetch(
        new Request(url.toString(), { method: "PUT", headers: fwdHeaders, body: bodyText })
      );
      if (syncResp.status !== 503) return syncResp;
    } catch {
      // Container cold/offline fallback
    }
    return Response.json({
      tenant_id: tenantId,
      shard_id: shardId,
      window_date: windowDate,
      daily_run_limit: parsed.daily_run_limit ?? null,
      daily_token_limit: parsed.daily_token_limit ?? null,
    });
  }

  if (url.pathname === "/v1/runs" && request.method === "GET") {
    const rows = await env.DB.prepare(
      `SELECT run_id, tenant_id, model, provider, status, created_at, completed_at
       FROM execution_runs WHERE tenant_id = ?1 ORDER BY created_at DESC LIMIT 100`
    )
      .bind(tenantId)
      .all();
    return Response.json(rows.results ?? []);
  }

  const runMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)$/);
  if (runMatch && request.method === "GET") {
    const runId = safePathSegment(runMatch[1]);
    if (!runId) return edgeErrorJson(400, "bad_request", "invalid run_id");
    const row = await env.DB.prepare(
      `SELECT * FROM execution_runs WHERE run_id = ?1 LIMIT 1`
    )
      .bind(runId)
      .first<{ tenant_id: string }>();
    if (!row) return edgeErrorJson(404, "not_found", `run '${runId}' not found`);
    if (row.tenant_id !== tenantId) {
      return edgeErrorJson(403, "cross_tenant_forbidden", "resource belongs to another tenant");
    }
    return Response.json(row);
  }

  const resultMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)\/result$/);
  if (resultMatch && request.method === "GET") {
    const runId = safePathSegment(resultMatch[1]);
    if (!runId) return edgeErrorJson(400, "bad_request", "invalid run_id");
    const authz = await authorizeRunAccess(env, tenantId, runId);
    if (authz instanceof Response) return authz;
    const obj = await env.ARTIFACTS.get(`tenants/${tenantId}/runs/${runId}/result.json`);
    if (!obj) return edgeErrorJson(404, "not_found", `result for run '${runId}' not found`);
    if (authz.status.toUpperCase() === "SUCCEEDED") {
      await env.DB.prepare(
        `UPDATE execution_runs SET status = 'DELIVERED'
         WHERE run_id = ?1 AND tenant_id = ?2 AND UPPER(status) = 'SUCCEEDED'`
      )
        .bind(runId, tenantId)
        .run();
    }
    const headers: Record<string, string> = {
      "content-type": "application/json",
      "cache-control": "private, max-age=300, immutable",
    };
    if (obj.httpEtag) headers["etag"] = obj.httpEtag;
    return new Response(obj.body, { headers });
  }

  const manifestMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)\/manifest$/);
  if (manifestMatch && request.method === "GET") {
    const runId = safePathSegment(manifestMatch[1]);
    if (!runId) return edgeErrorJson(400, "bad_request", "invalid run_id");
    const authz = await authorizeRunAccess(env, tenantId, runId);
    if (authz instanceof Response) return authz;
    const obj = await env.ARTIFACTS.get(`tenants/${tenantId}/runs/${runId}/manifest.json`);
    if (!obj) return edgeErrorJson(404, "not_found", `manifest for run '${runId}' not found`);
    const headers: Record<string, string> = {
      "content-type": "application/json",
      "cache-control": "private, max-age=300, immutable",
    };
    if (obj.httpEtag) headers["etag"] = obj.httpEtag;
    return new Response(obj.body, { headers });
  }

  const eventsMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)\/events$/);
  if (eventsMatch && request.method === "GET") {
    const runId = safePathSegment(eventsMatch[1]);
    if (!runId) return edgeErrorJson(400, "bad_request", "invalid run_id");
    const authz = await authorizeRunAccess(env, tenantId, runId);
    if (authz instanceof Response) return authz;
    const hubId = env.STREAM_HUB.idFromName(`${tenantId}:${runId}`);
    return env.STREAM_HUB.get(hubId).fetch(request);
  }

  return null;
}

export async function checkEdgeDailyQuota(
  env: Env,
  tenantId: string
): Promise<Response | null> {
  const windowDate = new Date().toISOString().slice(0, 10);
  const tierRow = await resolveEffectiveTierRow(env, tenantId);
  if (!tierRow) return null;
  const maxRuns = tierRow.custom_daily_run_limit ?? tierRow.daily_run_limit;
  const maxTokens = tierRow.custom_daily_token_limit ?? tierRow.daily_token_limit;
  const usage = await env.DB.prepare(
    `SELECT runs_used, tokens_used FROM tenant_usage_counters
     WHERE tenant_id = ?1 AND window_date = ?2`
  )
    .bind(tenantId, windowDate)
    .first<{ runs_used: number; tokens_used: number }>();
  const runsUsed = usage?.runs_used ?? 0;
  const tokensUsed = usage?.tokens_used ?? 0;
  if (runsUsed >= maxRuns) {
    return edgeErrorJson(
      429,
      "quota_exceeded",
      `Daily run quota (${maxRuns}) exhausted for ${windowDate}`,
      { scope: "tenant_daily_runs" }
    );
  }
  if (tokensUsed >= maxTokens) {
    return edgeErrorJson(
      429,
      "quota_exceeded",
      `Daily token quota (${maxTokens}) exhausted for ${windowDate}`,
      { scope: "tenant_daily_tokens" }
    );
  }
  return null;
}
