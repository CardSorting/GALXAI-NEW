// [LAYER: INFRASTRUCTURE]
import { isTerminalRunEvent, safeJsonParse } from "./shared";
import type { Env } from "./worker_auth";

export class StreamHubDO {
  private sseSubscribers = new Set<ReadableStreamDefaultController<Uint8Array>>();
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
      const rawBody = await request.text();
      let body: { event: string; data: unknown };
      try {
        body = JSON.parse(rawBody) as { event: string; data: unknown };
      } catch {
        return new Response("invalid json", { status: 400 });
      }
      if (!body || typeof body.event !== "string") {
        return new Response("missing event", { status: 400 });
      }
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
             WHERE run_id = ?1 AND tenant_id = ?2 AND UPPER(status) = 'STREAMING'`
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
      if (inserted.id > 2000 && inserted.id % 250 === 0) {
        this.state.storage.sql.exec(`DELETE FROM events WHERE id <= ?1`, inserted.id - 2000);
      }
      const sseFrame = this.encoder.encode(
        `id: ${inserted.id}\nevent: ${body.event}\ndata: ${dataStr}\n\n`
      );
      const terminal = isTerminalRunEvent(body.event);
      for (const ctrl of this.sseSubscribers) {
        try {
          ctrl.enqueue(sseFrame);
          if (terminal) {
            this.sseSubscribers.delete(ctrl);
            try {
              ctrl.close();
            } catch {
              // stream already closed
            }
          }
        } catch {
          this.sseSubscribers.delete(ctrl);
        }
      }
      for (const ws of this.state.getWebSockets()) {
        try {
          ws.send(JSON.stringify(frameObj));
          if (terminal) {
            ws.close(1000, "run_terminal");
          }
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
      let wsTerminal = false;
      for (const row of backlog) {
        if (isTerminalRunEvent(row.event)) {
          wsTerminal = true;
        }
        server.send(
          JSON.stringify({
            id: row.id,
            event: row.event,
            data: safeJsonParse(row.data),
            created_at: row.created_at,
          })
        );
      }
      if (wsTerminal) {
        server.close(1000, "run_terminal");
      }
      return new Response(null, { status: 101, webSocket: client });
    }

    // Standard SSE stream with synchronous backlog enqueue (avoids TransformStream backpressure deadlock)
    let activeCtrl: ReadableStreamDefaultController<Uint8Array> | null = null;
    const readable = new ReadableStream<Uint8Array>({
      start: (controller) => {
        activeCtrl = controller;
        let sawTerminal = false;
        for (const row of backlog) {
          if (isTerminalRunEvent(row.event)) {
            sawTerminal = true;
          }
          controller.enqueue(
            this.encoder.encode(`id: ${row.id}\nevent: ${row.event}\ndata: ${row.data}\n\n`)
          );
        }
        if (sawTerminal) {
          controller.close();
          activeCtrl = null;
          return;
        }
        this.sseSubscribers.add(controller);
      },
      cancel: () => {
        if (activeCtrl) {
          this.sseSubscribers.delete(activeCtrl);
          activeCtrl = null;
        }
      },
    });
    request.signal?.addEventListener("abort", () => {
      if (activeCtrl) {
        this.sseSubscribers.delete(activeCtrl);
        try {
          activeCtrl.close();
        } catch {
          // ignore already closed controller
        }
        activeCtrl = null;
      }
    });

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
    const url = new URL(request.url);
    let parsed: { identity?: string; payload_digest?: string; run_id?: string };
    try {
      parsed = (await request.json()) as {
        identity?: string;
        payload_digest?: string;
        run_id?: string;
      };
    } catch {
      return Response.json(
        { error: { code: "bad_request", message: "invalid json" } },
        { status: 400 }
      );
    }
    const identity = parsed.identity ?? "";
    if (!identity) {
      return Response.json(
        { error: { code: "bad_request", message: "identity required" } },
        { status: 400 }
      );
    }
    const key = parsed.payload_digest
      ? `flight:${identity}:${parsed.payload_digest}`
      : `flight:${identity}`;
    const now = Date.now();
    if (url.pathname.endsWith("/release")) {
      const existing = await this.state.storage.get<{ run_id: string }>(key);
      if (existing && (!parsed.run_id || existing.run_id === parsed.run_id)) {
        await this.state.storage.delete(key);
        return Response.json({ released: true });
      }
      return Response.json({ released: false });
    }
    const allFlights = await this.state.storage.list<{ expires_at: number }>({ prefix: "flight:" });
    for (const [k, v] of allFlights) {
      if (k !== key && (!v || v.expires_at <= now)) {
        await this.state.storage.delete(k);
      }
    }
    const existing = await this.state.storage.get<{ run_id: string; expires_at: number }>(key);
    if (existing && existing.expires_at > now) {
      return Response.json({ role: "follower", run_id: existing.run_id });
    }
    const leaderRunId = `run_${crypto.randomUUID().replace(/-/g, "")}`;
    await this.state.storage.put(key, {
      run_id: leaderRunId,
      expires_at: now + 60_000,
    });
    return Response.json({ role: "leader", run_id: leaderRunId });
  }
}

export class GalxaiContainer {
  private bootPromise: Promise<void> | null = null;

  constructor(private state: DurableObjectState, private env: Env) {}

  private buildForwardedRequest(request: Request): Request {
    const incoming = new URL(request.url);
    const fwdHeaders = new Headers(request.headers);
    if (!this.env.LOCAL_CONTAINER_URL || !fwdHeaders.has("x-forwarded-host")) {
      fwdHeaders.set("x-forwarded-host", incoming.host);
    }
    if (!this.env.LOCAL_CONTAINER_URL || !fwdHeaders.has("x-forwarded-proto")) {
      fwdHeaders.set("x-forwarded-proto", incoming.protocol.replace(/:$/, "") || "https");
    }
    return new Request(request, { headers: fwdHeaders });
  }

  private async ensureBooted(container: ContainerControl): Promise<void> {
    if (container.running) return;
    if (!this.bootPromise) {
      this.bootPromise = (async () => {
        const envMap: Record<string, string> = {
          GALXAI_CLOUDFLARE: "1",
          GALXAI_MASTER_SECRET: this.env.GALXAI_MASTER_SECRET,
          CF_AI_GATEWAY_ID: this.env.CF_AI_GATEWAY_ID,
        };
        if (this.env.GALXAI_INTERNAL_SECRET) {
          envMap.GALXAI_INTERNAL_SECRET = this.env.GALXAI_INTERNAL_SECRET;
        }
        if (this.env.CLOUDFLARE_ACCOUNT_ID) {
          envMap.CLOUDFLARE_ACCOUNT_ID = this.env.CLOUDFLARE_ACCOUNT_ID;
        }
        if (this.env.GALXAI_CORS_ORIGINS) {
          envMap.GALXAI_CORS_ORIGINS = this.env.GALXAI_CORS_ORIGINS;
        }
        if (this.env.GALXAI_PUBLIC_BASE_URL) {
          envMap.GALXAI_PUBLIC_BASE_URL = this.env.GALXAI_PUBLIC_BASE_URL;
        }
        await container.start({ enableInternet: true, env: envMap });
        const tcp = container.getTcpPort(8080);
        for (let attempt = 0; attempt < 20; attempt++) {
          try {
            const probe = await tcp.fetch("http://container/healthz");
            if (probe.ok) break;
          } catch {
            // wait for container listener startup
          }
          await new Promise((r) => setTimeout(r, 150));
        }
      })().finally(() => {
        this.bootPromise = null;
      });
    }
    await this.bootPromise;
  }

  async fetch(request: Request): Promise<Response> {
    const fwdReq = this.buildForwardedRequest(request);
    // When deployed on Cloudflare Containers, start via ctx.container API and proxy to port 8080 (`galxai serve --cloudflare`).
    const container = this.state.container;
    if (container) {
      if (typeof container.getTcpPort === "function") {
        await this.ensureBooted(container);
        return container.getTcpPort(8080).fetch(fwdReq);
      }
      if (typeof container.fetch === "function") {
        return container.fetch(fwdReq);
      }
    }
    // Local internal testing fallback: forward to local `galxai serve --local` when configured in wrangler.local.toml.
    if (this.env.LOCAL_CONTAINER_URL) {
      const incoming = new URL(request.url);
      const targetBase = this.env.LOCAL_CONTAINER_URL.replace(/\/+$/, "");
      const targetUrl = `${targetBase}${incoming.pathname}${incoming.search}`;
      const hasBody = request.method !== "GET" && request.method !== "HEAD";
      try {
        return await fetch(
          new Request(targetUrl, {
            method: request.method,
            headers: fwdReq.headers,
            body: hasBody ? fwdReq.body : undefined,
          })
        );
      } catch (err) {
        return Response.json(
          {
            error: {
              code: "local_container_unreachable",
              message: err instanceof Error ? err.message : String(err),
            },
            target: targetUrl,
          },
          { status: 503 }
        );
      }
    }
    return Response.json(
      {
        error: {
          code: "container_unavailable",
          message: "No active GalxaiContainer or LOCAL_CONTAINER_URL configured",
        },
        ai_gateway: this.env.CF_AI_GATEWAY_ID,
        url: request.url,
      },
      { status: 503 }
    );
  }
}

/**
 * Cloudflare Durable Object SQLite coordinator replacing Redis in production
 * for linearizable state CAS, lease locks, and change-cursor invalidation across
 * horizontal GalxaiContainer replicas.
 */
export class CmsCoordinationDO {
  constructor(private state: DurableObjectState, _env: Env) {
    this.state.storage.sql.exec(`
      CREATE TABLE IF NOT EXISTS coord_state (
        state_key TEXT PRIMARY KEY,
        version INTEGER NOT NULL,
        value_b64 TEXT NOT NULL,
        updated_at_ms INTEGER NOT NULL
      );
      CREATE TABLE IF NOT EXISTS coord_leases (
        lock_key TEXT PRIMARY KEY,
        owner TEXT NOT NULL,
        expires_at_ms INTEGER NOT NULL
      );
      CREATE TABLE IF NOT EXISTS coord_changes (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        state_key TEXT NOT NULL,
        version INTEGER NOT NULL,
        deleted INTEGER NOT NULL DEFAULT 0
      );
    `);
  }

  private emitChange(stateKey: string, version: number, deleted: boolean): void {
    const { seq } = this.state.storage.sql
      .exec<{ seq: number }>(
        `INSERT INTO coord_changes (state_key, version, deleted) VALUES (?1, ?2, ?3) RETURNING seq`,
        stateKey,
        version,
        deleted ? 1 : 0
      )
      .one();
    if (seq > 2000 && seq % 250 === 0) {
      this.state.storage.sql.exec(`DELETE FROM coord_changes WHERE seq <= ?1`, seq - 2000);
    }
    const frame = JSON.stringify({ seq, state_key: stateKey, key: stateKey, version, deleted });
    for (const ws of this.state.getWebSockets()) {
      try {
        ws.send(frame);
      } catch {
        ws.close(1011, "send_failed");
      }
    }
  }

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);
    const path = url.pathname;
    const nowMs = Date.now();

    if (request.headers.get("upgrade")?.toLowerCase() === "websocket") {
      const pair = new WebSocketPair();
      const [client, server] = Object.values(pair);
      this.state.acceptWebSocket(server);
      return new Response(null, { status: 101, webSocket: client });
    }

    if (request.method === "GET" && path.endsWith("/ver")) {
      const key = url.searchParams.get("key") ?? "";
      const row = this.state.storage.sql
        .exec<{ version: number }>(`SELECT version FROM coord_state WHERE state_key = ?1`, key)
        .toArray()[0];
      return Response.json({ version: row?.version ?? 0 });
    }

    if (request.method === "GET" && path.endsWith("/state")) {
      const key = url.searchParams.get("key") ?? "";
      const row = this.state.storage.sql
        .exec<{ version: number; value_b64: string }>(
          `SELECT version, value_b64 FROM coord_state WHERE state_key = ?1`,
          key
        )
        .toArray()[0];
      if (!row) {
        return Response.json({ exists: false, version: 0, value_b64: null });
      }
      return Response.json({ exists: true, version: row.version, value_b64: row.value_b64 });
    }

    if (request.method === "GET" && path.endsWith("/changes")) {
      const since = Number(url.searchParams.get("since") ?? "0") || 0;
      const changes = this.state.storage.sql
        .exec<{ seq: number; state_key: string; version: number; deleted: number }>(
          `SELECT seq, state_key, version, deleted FROM coord_changes WHERE seq > ?1 ORDER BY seq ASC LIMIT 200`,
          since
        )
        .toArray();
      return Response.json({ changes });
    }

    const readJson = async <T>(): Promise<T | null> => {
      try {
        return (await request.json()) as T;
      } catch {
        return null;
      }
    };

    if (request.method === "POST" && path.endsWith("/cas")) {
      const body = await readJson<{
        key: string;
        expected_ver?: number | null;
        next_ver?: number | null;
        value_b64: string;
      }>();
      if (!body || typeof body.key !== "string" || typeof body.value_b64 !== "string") {
        return Response.json(
          { error: { code: "bad_request", message: "invalid cas payload" } },
          { status: 400 }
        );
      }
      const row = this.state.storage.sql
        .exec<{ version: number }>(
          `SELECT version FROM coord_state WHERE state_key = ?1`,
          body.key
        )
        .toArray()[0];
      const cur = row?.version ?? 0;
      if (body.expected_ver !== undefined && body.expected_ver !== null && cur !== body.expected_ver) {
        return Response.json({ committed: false, version: cur }, { status: 409 });
      }
      const nextVer = body.next_ver ?? Math.max(cur + 1, 1);
      this.state.storage.sql.exec(
        `INSERT INTO coord_state (state_key, version, value_b64, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(state_key) DO UPDATE SET
           version = excluded.version,
           value_b64 = excluded.value_b64,
           updated_at_ms = excluded.updated_at_ms`,
        body.key,
        nextVer,
        body.value_b64,
        nowMs
      );
      this.emitChange(body.key, nextVer, false);
      return Response.json({ committed: true, version: nextVer });
    }

    if (request.method === "POST" && path.endsWith("/del")) {
      const body = await readJson<{ keys: string[] }>();
      if (!body) {
        return Response.json(
          { error: { code: "bad_request", message: "invalid del payload" } },
          { status: 400 }
        );
      }
      for (const k of body.keys ?? []) {
        const row = this.state.storage.sql
          .exec<{ version: number }>(
            `SELECT version FROM coord_state WHERE state_key = ?1`,
            k
          )
          .toArray()[0];
        const tombstoneVer = (row?.version ?? 0) + 1;
        this.state.storage.sql.exec(`DELETE FROM coord_state WHERE state_key = ?1`, k);
        this.emitChange(k, tombstoneVer, true);
      }
      return Response.json({ deleted: true });
    }

    if (request.method === "POST" && path.endsWith("/lease/acquire")) {
      const body = await readJson<{ key: string; owner: string; ttl_ms: number }>();
      if (!body || typeof body.key !== "string" || typeof body.owner !== "string") {
        return Response.json(
          { error: { code: "bad_request", message: "invalid lease payload" } },
          { status: 400 }
        );
      }
      const ttl = Math.max(100, body.ttl_ms || 10_000);
      this.state.storage.sql.exec(`DELETE FROM coord_leases WHERE expires_at_ms <= ?1`, nowMs);
      const cur = this.state.storage.sql
        .exec<{ owner: string; expires_at_ms: number }>(
          `SELECT owner, expires_at_ms FROM coord_leases WHERE lock_key = ?1`,
          body.key
        )
        .toArray()[0];
      if (cur && cur.expires_at_ms > nowMs && cur.owner !== body.owner) {
        return Response.json({ acquired: false }, { status: 409 });
      }
      this.state.storage.sql.exec(
        `INSERT INTO coord_leases (lock_key, owner, expires_at_ms) VALUES (?1, ?2, ?3)
         ON CONFLICT(lock_key) DO UPDATE SET owner = excluded.owner, expires_at_ms = excluded.expires_at_ms`,
        body.key,
        body.owner,
        nowMs + ttl
      );
      return Response.json({ acquired: true });
    }

    if (request.method === "POST" && path.endsWith("/lease/release")) {
      const body = await readJson<{ key: string; owner: string }>();
      if (!body || typeof body.key !== "string" || typeof body.owner !== "string") {
        return Response.json(
          { error: { code: "bad_request", message: "invalid release payload" } },
          { status: 400 }
        );
      }
      const cur = this.state.storage.sql
        .exec<{ owner: string }>(`SELECT owner FROM coord_leases WHERE lock_key = ?1`, body.key)
        .toArray()[0];
      if (!cur || cur.owner !== body.owner) {
        return Response.json({ released: false });
      }
      this.state.storage.sql.exec(
        `DELETE FROM coord_leases WHERE lock_key = ?1 AND owner = ?2`,
        body.key,
        body.owner
      );
      return Response.json({ released: true });
    }

    return Response.json({ error: "not_found" }, { status: 404 });
  }

  async webSocketMessage(_ws: WebSocket, _message: string | ArrayBuffer): Promise<void> {}
  async webSocketClose(ws: WebSocket, code: number, reason: string): Promise<void> {
    ws.close(code, reason);
  }
}
