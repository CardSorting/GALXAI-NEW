// [LAYER: INFRASTRUCTURE]
// Cloudflare Workers + Durable Objects (SQLite + WebSocket Hibernation) + D1 + R2 + Queues + KV + Containers
import {
  type DispatchMessage,
  type Env,
  authenticatePrincipal,
  constantTimeEqual,
  isPublicCmsRequest,
  recordAuthAudit,
  requiredPermissionForRoute,
  edgeSha256Hex,
} from "./worker_auth";
import {
  checkEdgeDailyQuota,
  edgeErrorJson,
  handleEdgeAuthAndControlRoutes,
} from "./worker_edge";
import { handlePublicEdgeAuthRoutes } from "./worker_auth_routes";
import { handleEdgeCommerceRoute, pruneStaleEdgeCarts } from "./worker_commerce";
import {
  handleInternalEmailSendRoute,
  handleWorkerInboundEmail,
} from "./worker_email";

export type { Env };

function resolveAllowedCorsOrigin(origin: string | null, env: Env): string | null {
  if (!origin) return null;
  if (env.LOCAL_CONTAINER_URL) {
    try {
      const parsed = new URL(origin);
      if (
        parsed.protocol === "http:" &&
        (parsed.hostname === "127.0.0.1" || parsed.hostname === "localhost")
      ) {
        return origin;
      }
    } catch {
      // fall through to configured CORS allowlist
    }
  }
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
  if (!allowOrigin || resp.status === 101 || (resp as { webSocket?: unknown }).webSocket) {
    return resp;
  }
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
        return edgeErrorJson(503, "internal_secret_not_configured", "GALXAI_INTERNAL_SECRET unset");
      }
      const provided = request.headers.get("x-galxai-internal-secret") ?? "";
      if (!(await constantTimeEqual(provided, env.GALXAI_INTERNAL_SECRET))) {
        return edgeErrorJson(401, "unauthorized", "invalid internal secret");
      }
      const [, rawTid, rawRid] = streamPubMatch;
      const pubTenantId = decodeURIComponent(rawTid);
      const pubRunId = decodeURIComponent(rawRid);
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

    // Internal container -> CmsCoordinationDO linearizable state/CAS/lease bridge
    const coordMatch = url.pathname.match(/^\/internal\/coordination\/([^/]+)(\/.*)$/);
    if (coordMatch) {
      if (!env.GALXAI_INTERNAL_SECRET) {
        return edgeErrorJson(503, "internal_secret_not_configured", "GALXAI_INTERNAL_SECRET unset");
      }
      const provided = request.headers.get("x-galxai-internal-secret") ?? "";
      if (!(await constantTimeEqual(provided, env.GALXAI_INTERNAL_SECRET))) {
        return edgeErrorJson(401, "unauthorized", "invalid internal secret");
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

    if (url.pathname === "/internal/email/send" && request.method === "POST") {
      return handleInternalEmailSendRoute(request, env);
    }

    if (url.pathname.startsWith("/internal/")) {
      return edgeErrorJson(403, "forbidden", "external access to /internal/* blocked");
    }

    const pubAuthResp = await handlePublicEdgeAuthRoutes(request, url, env);
    if (pubAuthResp) return pubAuthResp;

    const isPublicCms = isPublicCmsRequest(request.method, url.pathname);
    const principal = await authenticatePrincipal(request, env);
    if (!principal && !isPublicCms && url.pathname.startsWith("/v1/")) {
      return edgeErrorJson(401, "unauthorized", "missing or invalid bearer credential");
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
        return edgeErrorJson(
          403,
          "forbidden",
          `role '${principal.roleId}' lacks permission '${needed}'`,
          { required_permission: needed, role: principal.roleId }
        );
      }
    }

    const fwdHeaders = new Headers(request.headers);
    for (const h of [
      "x-galxai-tenant-id",
      "x-galxai-role-id",
      "x-galxai-account-id",
      "x-galxai-permissions",
      "x-galxai-internal-secret",
      "x-galxai-flight-role",
      "x-galxai-flight-run-id",
    ]) {
      fwdHeaders.delete(h);
    }
    if (!env.LOCAL_CONTAINER_URL) {
      fwdHeaders.set("x-forwarded-host", url.host);
      fwdHeaders.set("x-forwarded-proto", url.protocol.replace(/:$/, "") || "https");
    }
    const cmsWriteOrReadPerm =
      request.method === "GET" ||
      request.method === "HEAD" ||
      url.pathname === "/v1/cms/themes/recommend"
        ? "accounts:read"
        : "accounts:write";
    if (principal && (!isPublicCms || principal.permissions.includes(cmsWriteOrReadPerm))) {
      fwdHeaders.set("x-galxai-tenant-id", principal.tenantId);
      fwdHeaders.set("x-galxai-role-id", principal.roleId);
      if (principal.accountId) {
        fwdHeaders.set("x-galxai-account-id", principal.accountId);
      }
      fwdHeaders.set("x-galxai-permissions", principal.permissions.join(","));
      if (env.GALXAI_INTERNAL_SECRET) {
        fwdHeaders.set("x-galxai-internal-secret", env.GALXAI_INTERNAL_SECRET);
      }
    }

    const useEdgeControlPlane = !env.LOCAL_CONTAINER_URL;
    if (principal) {
      const edgeResp = await handleEdgeAuthAndControlRoutes(
        request,
        url,
        env,
        principal,
        useEdgeControlPlane,
        fwdHeaders
      );
      if (edgeResp) return edgeResp;
    }

    const commerceResp = await handleEdgeCommerceRoute(
      request,
      url,
      env,
      principal,
      useEdgeControlPlane,
      fwdHeaders
    );
    if (commerceResp) return commerceResp;

    let edgePolicy = "direct";
    let flightToRelease: { identity: string; payloadDigest?: string; runId: string } | null = null;
    let bufferedBody: ArrayBuffer | null = null;

    if (url.pathname === "/v1/runs" && request.method === "POST" && tenantId) {
      const quotaErr = await checkEdgeDailyQuota(env, tenantId);
      if (quotaErr) return quotaErr;

      const bypass = request.headers.get("x-galxai-bypass") === "true";
      const idemKey =
        request.headers.get("idempotency-key") ?? request.headers.get("x-galxai-single-flight");
      const contentLen = Number(request.headers.get("content-length") ?? "0");
      if (Number.isFinite(contentLen) && contentLen > 1_048_576) {
        return edgeErrorJson(413, "payload_too_large", "Run payload exceeds 1 MiB limit");
      }
      if (bypass || !idemKey) {
        edgePolicy = "selective-bypass";
      } else {
        bufferedBody = await request.arrayBuffer();
        if (bufferedBody.byteLength > 1_048_576) {
          return edgeErrorJson(413, "payload_too_large", "Run payload exceeds 1 MiB limit");
        }
        const payloadDigest = await edgeSha256Hex(new TextDecoder().decode(bufferedBody));
        const identity = `${tenantId}:${idemKey}`;
        const sfId = env.SINGLE_FLIGHT.idFromName(`${identity}:${payloadDigest}`);
        const sfResp = await env.SINGLE_FLIGHT.get(sfId).fetch("http://do.internal/join", {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ identity, payload_digest: payloadDigest }),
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
          const stUpper = existingRun?.status?.toUpperCase();
          if (existingRun && (stUpper === "SUCCEEDED" || stUpper === "DELIVERED")) {
            return Response.json(
              {
                run_id: existingRun.run_id,
                status: "accepted",
                run_status: "Succeeded",
                status_url: `/v1/runs/${existingRun.run_id}`,
                events_url: `/v1/runs/${existingRun.run_id}/events`,
                result_url: `/v1/runs/${existingRun.run_id}/result`,
              },
              {
                status: 202,
                headers: {
                  "x-galxai-policy": "edge-coalesced-hit",
                  "x-galxai-run-id": existingRun.run_id,
                },
              }
            );
          }
        } else {
          flightToRelease = { identity, payloadDigest, runId: flight.run_id };
        }
        edgePolicy = flight.role === "follower" ? "single-flight-follower" : "single-flight-leader";
        fwdHeaders.set("x-galxai-flight-role", flight.role);
        fwdHeaders.set("x-galxai-flight-run-id", flight.run_id);
      }
    }
    fwdHeaders.set("x-galxai-policy", edgePolicy);

    const containerId = env.GALXAI_CONTAINER.idFromName("galxai-primary");
    const hasBody = request.method !== "GET" && request.method !== "HEAD";
    const fwdReq = bufferedBody
      ? new Request(request.url, { method: request.method, headers: fwdHeaders, body: bufferedBody })
      : new Request(request, { headers: fwdHeaders });
    const containerResp = await env.GALXAI_CONTAINER.get(containerId).fetch(
      hasBody ? fwdReq : new Request(request, { headers: fwdHeaders })
    );
    if (flightToRelease && containerResp.status >= 400) {
      const sfId = env.SINGLE_FLIGHT.idFromName(
        `${flightToRelease.identity}:${flightToRelease.payloadDigest}`
      );
      await env.SINGLE_FLIGHT.get(sfId).fetch("http://do.internal/release", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({
          identity: flightToRelease.identity,
          payload_digest: flightToRelease.payloadDigest,
          run_id: flightToRelease.runId,
        }),
      });
    }
    return containerResp;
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
        const attempts = msg.attempts ?? 1;
        const preDispatch =
          !existing || ["CREATED", "VALIDATING", "ROUTING"].includes(existing.status.toUpperCase());
        if (preDispatch && attempts < 4) {
          msg.retry({ delaySeconds: 2 });
        } else {
          msg.ack();
        }
        continue;
      }

      const containerId = env.GALXAI_CONTAINER.idFromName("galxai-primary");
      const containerStub = env.GALXAI_CONTAINER.get(containerId);
      const headers: Record<string, string> = { "content-type": "application/json" };
      if (env.GALXAI_INTERNAL_SECRET) {
        headers["x-galxai-internal-secret"] = env.GALXAI_INTERNAL_SECRET;
      }
      try {
        const execResp = await containerStub.fetch("http://container.internal/internal/execute", {
          method: "POST",
          headers,
          body: JSON.stringify({ tenant_id, run_id, attempt_id: attemptId }),
        });
        if (execResp.ok || (execResp.status >= 400 && execResp.status < 500)) {
          msg.ack();
          continue;
        }
      } catch {
        // transient container/network error falls through to release attempt & retry
      }
      const existingAfter = await env.DB.prepare(
        `SELECT status FROM execution_runs WHERE run_id = ?1 AND tenant_id = ?2 LIMIT 1`
      )
        .bind(run_id, tenant_id)
        .first<{ status: string }>();
      const curStatus = existingAfter?.status?.toUpperCase() ?? "";
      if (["SUCCEEDED", "FAILED", "CANCELLED", "REJECTED", "UNKNOWN"].includes(curStatus)) {
        msg.ack();
        continue;
      }
      if ((msg.attempts ?? 1) >= 4) {
        await env.DB.prepare(
          `UPDATE execution_runs
           SET status = 'FAILED', attempt_id = NULL, error_message = COALESCE(error_message, 'queue delivery attempts exhausted')
           WHERE run_id = ?1 AND tenant_id = ?2 AND attempt_id = ?3
             AND UPPER(status) NOT IN ('SUCCEEDED', 'FAILED', 'CANCELLED', 'REJECTED', 'UNKNOWN')`
        )
          .bind(run_id, tenant_id, attemptId)
          .run();
        msg.ack();
        continue;
      }
      await env.DB.prepare(
        `UPDATE execution_runs SET status = 'DISPATCHED', attempt_id = NULL
         WHERE run_id = ?1 AND tenant_id = ?2 AND attempt_id = ?3 AND UPPER(status) = 'STREAMING'`
      )
        .bind(run_id, tenant_id, attemptId)
        .run();
      msg.retry();
    }
  },

  async scheduled(_event: ScheduledEvent, env: Env): Promise<void> {
    const pending = await env.DB.prepare(
      `SELECT entry_id, tenant_id, run_id FROM outbox_dispatch
       WHERE dispatched = 0 ORDER BY created_at ASC LIMIT 50`
    ).all<{ entry_id: string; tenant_id: string; run_id: string }>();

    for (const row of pending.results ?? []) {
      try {
        await env.DISPATCH_QUEUE.send({ tenant_id: row.tenant_id, run_id: row.run_id });
        await env.DB.batch([
          env.DB.prepare(`UPDATE outbox_dispatch SET dispatched = 1 WHERE entry_id = ?1`).bind(
            row.entry_id
          ),
          env.DB.prepare(
            `UPDATE execution_runs SET status = 'DISPATCHED'
             WHERE run_id = ?1 AND UPPER(status) = 'RESERVED'`
          ).bind(row.run_id),
        ]);
      } catch {
        // Leave dispatched = 0 so the next cron sweep retries enqueue safely
      }
    }

    const staleRuns = await env.DB.prepare(
      `SELECT tenant_id, run_id FROM execution_runs
       WHERE UPPER(status) = 'STREAMING'
         AND datetime(COALESCE(heartbeat_at, created_at)) < datetime('now', '-7 minutes')
       LIMIT 100`
    ).all<{ tenant_id: string; run_id: string }>();
    for (const stale of staleRuns.results ?? []) {
      await env.DB.prepare(
        `UPDATE execution_runs SET status = 'UNKNOWN', error_message = 'worker heartbeat expired'
         WHERE run_id = ?1 AND tenant_id = ?2 AND UPPER(status) = 'STREAMING'`
      )
        .bind(stale.run_id, stale.tenant_id)
        .run();
      const hubId = env.STREAM_HUB.idFromName(`${stale.tenant_id}:${stale.run_id}`);
      const pubUrl = new URL("http://do.internal/publish");
      pubUrl.searchParams.set("tenant_id", stale.tenant_id);
      pubUrl.searchParams.set("run_id", stale.run_id);
      await env.STREAM_HUB.get(hubId).fetch(pubUrl.toString(), {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({
          event: "run.unknown",
          data: { status: "unknown", error: "worker heartbeat expired" },
        }),
      });
    }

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
      // Best-effort sweep on cron tick
    }

    try {
      await pruneStaleEdgeCarts(env);
    } catch {
      // Best-effort edge cart sweep on cron tick
    }
  },

  async email(
    message: ForwardableEmailMessage,
    env: Env,
    ctx: ExecutionContext
  ): Promise<void> {
    await handleWorkerInboundEmail(message, env, ctx);
  },
};

export {
  CmsCoordinationDO,
  GalxaiContainer,
  SingleFlightDO,
  StreamHubDO,
} from "./durable_objects";
