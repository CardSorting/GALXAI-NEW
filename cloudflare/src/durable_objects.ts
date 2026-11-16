// [LAYER: INFRASTRUCTURE]
import { isTerminalRunEvent, safeJsonParse } from "./shared";
import type { Env } from "./worker";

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
            headers: request.headers,
            body: hasBody ? request.body : undefined,
          })
        );
      } catch (err) {
        return Response.json(
          {
            error: "local_container_unreachable",
            target: targetUrl,
            message: err instanceof Error ? err.message : String(err),
          },
          { status: 503 }
        );
      }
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
