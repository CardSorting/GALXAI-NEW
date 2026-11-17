// [LAYER: UI]
import http from "node:http";
import test from "node:test";
import assert from "node:assert/strict";
import { GalxaiClient } from "../src/lib/galxai-client.ts";
import {
  normalizeWireCacheStats,
  normalizeWirePool,
  normalizeWireShard,
  normalizeWireUsage,
} from "../src/lib/galxai-wire.ts";
import { readPromptAttachments } from "../src/lib/utils.ts";

const SIM_SETTINGS = {
  apiBaseUrl: "",
  bearerToken: "tok_tenant_a_secret",
  tenantId: "tenant_A",
  connectionMode: "simulation" as const,
  theme: "light" as const,
};

test("GalxaiClient simulation lists shards, pools, and executes streaming run", async () => {
  const client = new GalxaiClient(SIM_SETTINGS);
  const conn = await client.checkConnection();
  assert.equal(conn.mode, "simulation");

  const shards = await client.listShards();
  assert.ok(shards.length >= 3);

  const pools = await client.listPools();
  assert.ok(pools.length >= 2);

  let eventsCount = 0;
  let completedRunId = "";
  let errorMsg = "";

  await client.executeRun(
    {
      model: "claude-3-7-sonnet",
      pool_id: null,
      required_capabilities: ["Reasoning"],
      input: [{ role: "user", content: "Build a habit tracker" }],
      stream: true,
    },
    {
      onEvent: () => {
        eventsCount++;
      },
      onToken: () => {},
      onComplete: (result, manifest) => {
        completedRunId = result.run_id;
        assert.ok(manifest.result_checksum_sha256.length > 0);
      },
      onError: (msg) => {
        errorMsg = msg;
      },
    },
  );

  assert.equal(errorMsg, "");
  assert.ok(eventsCount >= 4);
  assert.ok(completedRunId.startsWith("run_"));
});

test("GalxaiClient simulation compresses text and stores CAS blob", async () => {
  const client = new GalxaiClient(SIM_SETTINGS);
  const comp = await client.compressPayload(
    "Basically we really want to actually test compression.",
  );
  assert.ok(comp.compressed_chars <= comp.original_chars);

  const blob = await client.storeCasBlob('{"hello":"world"}');
  assert.match(blob.hash, /^[0-9a-f]{64}$/);
  assert.equal(client.listLocalCasBlobs().length, 1);
});

test("GalxaiClient live mode failure invokes onError instead of throwing", async () => {
  const client = new GalxaiClient({
    ...SIM_SETTINGS,
    connectionMode: "live",
    apiBaseUrl: "http://127.0.0.1:1", // unreachable port
  });

  let errorMsg = "";
  let completed = false;

  const session = await client.executeRun(
    {
      model: "claude-3-7-sonnet",
      pool_id: null,
      required_capabilities: ["Reasoning"],
      input: [{ role: "user", content: "Test error path" }],
      stream: true,
    },
    {
      onEvent: () => {},
      onToken: () => {},
      onComplete: () => {
        completed = true;
      },
      onError: (msg) => {
        errorMsg = msg;
      },
    },
  );

  assert.equal(completed, false);
  assert.equal(session.status, "Failed");
  assert.ok(errorMsg.length > 0);
});

test("readPromptAttachments encodes binary images as base64 dataUrl and reads text files", async () => {
  const pngBytes = new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]);
  const imgFile = new File([pngBytes], "mockup.png", { type: "image/png" });
  const txtFile = new File(['{"theme":"violet"}'], "tokens.json", {
    type: "application/json",
  });

  const attachments = await readPromptAttachments([imgFile, txtFile]);
  assert.equal(attachments.length, 2);
  assert.equal(attachments[0].kind, "image");
  assert.equal(attachments[0].mimeType, "image/png");
  assert.ok(attachments[0].dataUrl?.startsWith("data:image/png;base64,"));
  assert.equal(attachments[1].kind, "file");
  assert.equal(attachments[1].textPreview, '{"theme":"violet"}');
});

test("GalxaiClient live mode consumes SSE events, result, and manifest over HTTP", async () => {
  const server = http.createServer((req, res) => {
    const url = req.url ?? "";
    if (req.method === "POST" && url === "/v1/runs") {
      res.writeHead(202, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify({
          run_id: "run_live_sse_1",
          status: "queued",
          run_status: "Queued",
          status_url: "/v1/runs/run_live_sse_1",
          events_url: "/v1/runs/run_live_sse_1/events",
          result_url: "/v1/runs/run_live_sse_1/result",
        }),
      );
      return;
    }
    if (req.method === "GET" && url === "/v1/runs/run_live_sse_1/events") {
      res.writeHead(200, { "Content-Type": "text/event-stream" });
      res.end(
        [
          'id: 1\nevent: run.queued\ndata: {"run_id":"run_live_sse_1"}\n\n',
          'id: 2\nevent: token.delta\ndata: {"delta":"Hello "}\n\n',
          'id: 3\nevent: token.delta\ndata: {"delta":"GALXAI!"}\n\n',
          'id: 4\nevent: run.settled\ndata: {"status":"Succeeded"}\n\n',
        ].join(""),
      );
      return;
    }
    if (req.method === "GET" && url === "/v1/runs/run_live_sse_1/result") {
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify({
          run_id: "run_live_sse_1",
          model: "gpt-4o",
          provider: "OpenAI",
          shard_id: "shard_live_1",
          pool_id: "pool_reasoning",
          output_text: "Hello GALXAI!",
          usage: { prompt_tokens: 10, completion_tokens: 4, total_tokens: 14 },
          latency_ms: 42,
          cache_hit: false,
        }),
      );
      return;
    }
    if (req.method === "GET" && url === "/v1/runs/run_live_sse_1/manifest") {
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify({
          run_id: "run_live_sse_1",
          tenant_id: "tenant_A",
          model: "gpt-4o",
          provider: "OpenAI",
          shard_id: "shard_live_1",
          pool_id: "pool_reasoning",
          result_checksum_sha256: "a".repeat(64),
          usage: { prompt_tokens: 10, completion_tokens: 4, total_tokens: 14 },
          created_at: new Date().toISOString(),
        }),
      );
      return;
    }
    res.writeHead(404);
    res.end();
  });

  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const addr = server.address();
  const port = typeof addr === "object" && addr ? addr.port : 0;

  try {
    const client = new GalxaiClient({
      ...SIM_SETTINGS,
      connectionMode: "live",
      apiBaseUrl: `http://127.0.0.1:${port}`,
    });

    const events: string[] = [];
    let streamedText = "";
    let finalOutput = "";

    const session = await client.executeRun(
      {
        model: "gpt-4o",
        pool_id: "pool_reasoning",
        required_capabilities: ["Reasoning"],
        input: [{ role: "user", content: "Say hi" }],
        stream: true,
      },
      {
        onEvent: (ev) => events.push(ev.event),
        onToken: (_d, acc) => {
          streamedText = acc;
        },
        onComplete: (res) => {
          finalOutput = res.output_text;
        },
        onError: (err) => {
          assert.fail(`Unexpected error: ${err}`);
        },
      },
    );

    assert.equal(session.status, "Succeeded");
    assert.deepEqual(events, ["run.queued", "token.delta", "token.delta", "run.settled"]);
    assert.equal(streamedText, "Hello GALXAI!");
    assert.equal(finalOutput, "Hello GALXAI!");
  } finally {
    server.close();
  }
});

test("GalxaiClient simulation isolates multi-tenant CMS apps and publishes to HEAV3NS-PRESS", async () => {
  const clientA = new GalxaiClient({ ...SIM_SETTINGS, tenantId: "tenant_A" });
  const clientB = new GalxaiClient({ ...SIM_SETTINGS, tenantId: "tenant_B" });

  const created = await clientA.createCmsApp({
    app_id: "cms_alpha",
    name: "Alpha Press",
    description: "Tenant A CMS",
    model: "claude-3-7-sonnet",
    files: [{ path: "src/App.tsx", language: "tsx", content: "export function App() { return null; }" }],
    pages: [{ slug: "home", title: "Home", badge: "Live", summary: "Welcome", body: ["Hello"] }],
  });
  assert.equal(created.tenant_id, "tenant_A");
  assert.equal(created.micro_revision, 1);

  const updated = await clientA.applyMicroUpdate("cms_alpha", { summary: "Updated via MICRO" });
  assert.equal(updated.micro_revision, 2);

  const published = await clientA.publishCmsApp("cms_alpha", {
    slug: "alpha-press",
    visibility: "public",
  });
  assert.equal(published.published?.publish_target, "heav3ns-press");
  assert.equal(published.published?.domain, "alpha-press.galx.ai");
  assert.equal(published.published?.published_url, "https://alpha-press.galx.ai");
  assert.equal(published.published?.bundle_cas_hash.length, 64);

  const listA = await clientA.listCmsApps();
  const listB = await clientB.listCmsApps();
  assert.ok(listA.some((a) => a.app_id === "cms_alpha"));
  assert.equal(listB.some((a) => a.app_id === "cms_alpha"), false);

  await clientA.deleteCmsApp("cms_alpha");
});

test("GalxaiClient simulation allocates unique galx.ai domains and rejects colliding explicit slugs", async () => {
  const clientA = new GalxaiClient({ ...SIM_SETTINGS, tenantId: "tenant_dom_a" });
  const clientB = new GalxaiClient({ ...SIM_SETTINGS, tenantId: "tenant_dom_b" });

  await clientA.createCmsApp({
    app_id: "cms_dom_1",
    name: "Nova Press",
    description: "First Nova",
    model: "gpt-4o",
    files: [{ path: "src/App.tsx", language: "tsx", content: "export function App() { return null; }" }],
    pages: [],
  });
  await clientB.createCmsApp({
    app_id: "cms_dom_2",
    name: "Nova Press",
    description: "Second Nova",
    model: "gpt-4o",
    files: [{ path: "src/App.tsx", language: "tsx", content: "export function App() { return null; }" }],
    pages: [],
  });

  const pub1 = await clientA.publishCmsApp("cms_dom_1", { slug: "", visibility: "public" });
  const pub2 = await clientB.publishCmsApp("cms_dom_2", { slug: "", visibility: "public" });
  assert.equal(pub1.published?.domain, "nova-press.galx.ai");
  assert.ok(pub2.published?.domain?.endsWith(".galx.ai"));
  assert.notEqual(pub2.published?.domain, pub1.published?.domain);

  await assert.rejects(
    () => clientB.publishCmsApp("cms_dom_2", { slug: "nova-press", visibility: "public" }),
    /already claimed/i,
  );

  // Custom domain validation & cross-tenant collision rejection
  await assert.rejects(
    () =>
      clientA.publishCmsApp("cms_dom_1", {
        slug: "nova-press",
        visibility: "public",
        custom_domain: "https://bad.example.com/path",
      }),
    /bare hostname/i,
  );
  await clientA.publishCmsApp("cms_dom_1", {
    slug: "nova-press",
    visibility: "public",
    custom_domain: "docs.nova.io",
  });
  await assert.rejects(
    () =>
      clientB.publishCmsApp("cms_dom_2", {
        slug: pub2.published!.slug,
        visibility: "public",
        custom_domain: "docs.nova.io",
      }),
    /already claimed/i,
  );

  await clientA.deleteCmsApp("cms_dom_1");
  await clientB.deleteCmsApp("cms_dom_2");
});

test("galxai-wire normalizes Rust/Worker live payloads and live client endpoints", async () => {
  const shard = normalizeWireShard({
    shard_id: "sh_live",
    tenant_id: "tenant_A",
    provider: "google",
    max_concurrency: 4,
    active_leases: ["lease_1", "lease_2"],
    availability: "eligible",
    model_evidence: {
      "gemini-2.5-pro": {
        model_id: "gemini-2.5-pro",
        capabilities: ["reasoning", "low_latency", "streaming"],
        verified_at: "2026-11-16T00:00:00Z",
      },
    },
  });
  assert.equal(shard.provider, "Gemini");
  assert.equal(shard.active_leases, 2);
  assert.equal(shard.healthy, true);
  assert.equal(shard.model_evidence.length, 1);
  assert.deepEqual(shard.model_evidence[0].capabilities, ["Reasoning", "LowLatency", "Streaming"]);

  const pool = normalizeWirePool({
    pool_id: "pool_live",
    tenant_id: "tenant_A",
    name: "Edge Pool",
    selection_policy: "\"LeastLoaded\"",
    required_capabilities_json: '["reasoning","tools_and_code"]',
    supported_models_json: '["gpt-4o"]',
    shard_ids_json: '["sh_live"]',
    max_pool_concurrency: 8,
  });
  assert.equal(pool.policy, "LeastLoaded");
  assert.deepEqual(pool.shard_ids, ["sh_live"]);
  assert.deepEqual(pool.required_capabilities, ["Reasoning", "ToolsAndCode"]);

  const usage = normalizeWireUsage({
    run_id: "r1",
    tenant_id: "tenant_A",
    shard_id: "sh_live",
    provider: "anthropic",
    model: "claude-3-7-sonnet",
    usage: { prompt_tokens: 120, completion_tokens: 80, total_tokens: 200 },
    recorded_at: "2026-11-16T00:00:00Z",
  });
  assert.equal(usage.provider, "Anthropic");
  assert.equal(usage.total_tokens, 200);

  const stats = normalizeWireCacheStats({
    cache: { hit_count: 11, miss_count: 3, entry_count: 7 },
    efficiency: { single_flight_coalesced: 4, tokens_saved: 550, bytes_avoided_through_reuse: 2048 },
  });
  assert.equal(stats.cache.hits, 11);
  assert.equal(stats.cache.misses, 3);
  assert.equal(stats.cache.entries, 7);
  assert.equal(stats.cache.tokens_saved, 550);
  assert.equal(stats.efficiency.cas_dedup_bytes, 2048);

  const server = http.createServer(async (req, res) => {
    const url = req.url ?? "";
    const chunks: Buffer[] = [];
    for await (const c of req) chunks.push(c as Buffer);
    const rawBody = Buffer.concat(chunks).toString("utf8");
    if (req.method === "POST" && url === "/v1/compress") {
      const parsed = JSON.parse(rawBody);
      assert.ok(Array.isArray(parsed) && parsed[0]?.role === "user");
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify({
          optimized_messages: [{ role: "user", content: "hi" }],
          metrics: { compressed_bytes: 2, tokens_saved: 3 },
        }),
      );
      return;
    }
    if (req.method === "POST" && url === "/v1/cas") {
      assert.equal(rawBody, "hello-cas");
      res.writeHead(201, { "Content-Type": "application/json" });
      res.end(JSON.stringify({ key: "k", hash: "b".repeat(64), bytes: 9 }));
      return;
    }
    res.writeHead(404);
    res.end();
  });

  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const addr = server.address();
  const port = typeof addr === "object" && addr ? addr.port : 0;
  try {
    const liveClient = new GalxaiClient({
      ...SIM_SETTINGS,
      connectionMode: "live",
      apiBaseUrl: `http://127.0.0.1:${port}`,
    });
    const comp = await liveClient.compressPayload("hello    world");
    assert.equal(comp.compressed_text, "hi");
    assert.equal(comp.estimated_tokens_saved, 3);
    const blob = await liveClient.storeCasBlob("hello-cas");
    assert.equal(blob.hash, "b".repeat(64));
    assert.equal(blob.size_bytes, 9);
  } finally {
    server.close();
  }
});
