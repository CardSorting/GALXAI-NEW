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

async function authenticateTenant(request: Request, env: Env): Promise<string | null> {
  const auth = request.headers.get("authorization") ?? "";
  const token = auth.startsWith("Bearer ") ? auth.slice(7).trim() : "";
  if (!token) return null;

  const tokenHash = await sha256Hex(token);
  const cached = await env.TOKEN_CACHE.get(`tok:${tokenHash}`);
  if (cached) return cached;

  const row = await env.DB.prepare(`SELECT tenant_id FROM tenant_tokens WHERE token_hash = ?1`)
    .bind(tokenHash)
    .first<{ tenant_id: string }>();
  if (!row?.tenant_id) return null;

  await env.TOKEN_CACHE.put(`tok:${tokenHash}`, row.tenant_id, { expirationTtl: 300 });
  return row.tenant_id;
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

    // Internal container -> StreamHubDO publish bridge (fail-closed)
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
      await env.DB.prepare(
        `UPDATE execution_runs SET heartbeat_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE run_id = ?1 AND tenant_id = ?2 AND status = 'Streaming'`
      )
        .bind(pubRunId, pubTenantId)
        .run();
      const hubId = env.STREAM_HUB.idFromName(`${pubTenantId}:${pubRunId}`);
      return env.STREAM_HUB.get(hubId).fetch("http://do.internal/publish", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: request.body,
      });
    }

    const tenantId = await authenticateTenant(request, env);
    if (!tenantId && url.pathname.startsWith("/v1/")) {
      return Response.json({ error: "unauthorized" }, { status: 401 });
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

    // Native R2 artifact read endpoints at the edge
    const resultMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)\/result$/);
    if (resultMatch && request.method === "GET" && tenantId) {
      const obj = await env.ARTIFACTS.get(`tenants/${tenantId}/runs/${resultMatch[1]}/result.json`);
      if (!obj) return Response.json({ error: "artifact_not_found" }, { status: 404 });
      return new Response(obj.body, { headers: { "content-type": "application/json" } });
    }

    const manifestMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)\/manifest$/);
    if (manifestMatch && request.method === "GET" && tenantId) {
      const obj = await env.ARTIFACTS.get(`tenants/${tenantId}/runs/${manifestMatch[1]}/manifest.json`);
      if (!obj) return Response.json({ error: "artifact_not_found" }, { status: 404 });
      return new Response(obj.body, { headers: { "content-type": "application/json" } });
    }

    // Live SSE / WebSocket Hibernation stream via per-run StreamHubDO Durable Object
    const eventsMatch = url.pathname.match(/^\/v1\/runs\/([^/]+)\/events$/);
    if (eventsMatch && request.method === "GET" && tenantId) {
      const runId = eventsMatch[1];
      const hubId = env.STREAM_HUB.idFromName(`${tenantId}:${runId}`);
      return env.STREAM_HUB.get(hubId).fetch(request);
    }

    // Single-flight edge coordination for idempotent / deduplicated run submissions
    if (url.pathname === "/v1/runs" && request.method === "POST" && tenantId) {
      const idemKey =
        request.headers.get("idempotency-key") ?? request.headers.get("x-galxai-single-flight");
      if (idemKey) {
        const sfId = env.SINGLE_FLIGHT.idFromName(`${tenantId}:${idemKey}`);
        const sfResp = await env.SINGLE_FLIGHT.get(sfId).fetch("http://do.internal/join", {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ identity: `${tenantId}:${idemKey}` }),
        });
        const flight = (await sfResp.json()) as { role: string; run_id: string };
        const fwdHeaders = new Headers(request.headers);
        fwdHeaders.set("x-galxai-flight-role", flight.role);
        fwdHeaders.set("x-galxai-flight-run-id", flight.run_id);
        const containerId = env.GALXAI_CONTAINER.idFromName(tenantId);
        return env.GALXAI_CONTAINER.get(containerId).fetch(
          new Request(request, { headers: fwdHeaders })
        );
      }
    }

    // Route mutations and Tier 2 AgentEngine execution to Cloudflare Container
    const containerId = env.GALXAI_CONTAINER.idFromName(tenantId ?? "galxai-primary");
    return env.GALXAI_CONTAINER.get(containerId).fetch(request);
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

  constructor(private state: DurableObjectState, _env: Env) {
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
