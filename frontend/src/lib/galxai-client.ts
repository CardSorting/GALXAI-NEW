// [LAYER: UI]
import { sha256Hex } from "./utils.ts";
import type {
  AppSettings,
  CacheStatsResponse,
  CasBlob,
  CompressionResult,
  ExecutionResult,
  PoolRegistrationRequest,
  ProviderKind,
  RunEvent,
  RunManifest,
  RunSessionItem,
  RunSubmissionRequest,
  ShardRecord,
  ShardRegistrationRequest,
  UsageAttribution,
  WorkloadPool,
} from "@/types/galxai";

export interface StreamCallbacks {
  onEvent: (event: RunEvent) => void;
  onToken: (delta: string, accumulated: string) => void;
  onComplete: (result: ExecutionResult, manifest: RunManifest) => void;
  onError: (message: string) => void;
}

class LocalFabricSimulator {
  shards: ShardRecord[] = [
    {
      shard_id: "shard_a1_openai",
      tenant_id: "tenant_A",
      provider: "OpenAI",
      max_concurrency: 4,
      active_leases: 0,
      healthy: true,
      model_evidence: [
        {
          model_id: "gpt-4o",
          capabilities: ["Reasoning", "LowLatency", "ToolsAndCode", "Streaming"],
          verified_at: new Date(Date.now() - 1000 * 60 * 18).toISOString(),
        },
        {
          model_id: "o3-mini",
          capabilities: ["Reasoning", "ToolsAndCode", "Streaming"],
          verified_at: new Date(Date.now() - 1000 * 60 * 18).toISOString(),
        },
      ],
      created_at: new Date(Date.now() - 1000 * 60 * 45).toISOString(),
    },
    {
      shard_id: "shard_a2_anthropic",
      tenant_id: "tenant_A",
      provider: "Anthropic",
      max_concurrency: 4,
      active_leases: 0,
      healthy: true,
      model_evidence: [
        {
          model_id: "claude-3-7-sonnet",
          capabilities: ["Reasoning", "ToolsAndCode", "Streaming", "LongContext"],
          verified_at: new Date(Date.now() - 1000 * 60 * 14).toISOString(),
        },
      ],
      created_at: new Date(Date.now() - 1000 * 60 * 40).toISOString(),
    },
    {
      shard_id: "shard_a3_gemini",
      tenant_id: "tenant_A",
      provider: "Gemini",
      max_concurrency: 6,
      active_leases: 0,
      healthy: true,
      model_evidence: [
        {
          model_id: "gemini-2.5-pro",
          capabilities: ["Reasoning", "LowLatency", "ToolsAndCode", "Streaming", "LongContext"],
          verified_at: new Date(Date.now() - 1000 * 60 * 9).toISOString(),
        },
      ],
      created_at: new Date(Date.now() - 1000 * 60 * 30).toISOString(),
    },
  ];

  pools: WorkloadPool[] = [
    {
      pool_id: "pool_reasoning",
      tenant_id: "tenant_A",
      name: "Reasoning Pool",
      required_capabilities: ["Reasoning"],
      supported_models: ["gpt-4o", "claude-3-7-sonnet", "gemini-2.5-pro", "o3-mini"],
      shard_ids: ["shard_a1_openai", "shard_a2_anthropic", "shard_a3_gemini"],
      policy: "LeastLoaded",
      max_pool_concurrency: 10,
    },
    {
      pool_id: "pool_fast",
      tenant_id: "tenant_A",
      name: "Fast Inference Pool",
      required_capabilities: ["LowLatency"],
      supported_models: ["gpt-4o", "gemini-2.5-pro"],
      shard_ids: ["shard_a1_openai", "shard_a3_gemini"],
      policy: "LeastLoaded",
      max_pool_concurrency: 8,
    },
  ];

  cacheStats: CacheStatsResponse = {
    cache: {
      hits: 14,
      misses: 5,
      entries: 9,
      tokens_saved: 18420,
    },
    efficiency: {
      single_flight_coalesced: 3,
      compression_ratio_avg: 0.34,
      cas_dedup_bytes: 128400,
    },
  };

  usages: UsageAttribution[] = [];
  casBlobs: Map<string, CasBlob> = new Map();
  promptCache: Map<string, string> = new Map();

  selectShard(req: RunSubmissionRequest): { shard: ShardRecord; poolId: string } {
    const pool =
      this.pools.find((p) => p.pool_id === req.pool_id) ??
      this.pools.find(
        (p) =>
          p.supported_models.length === 0 || p.supported_models.includes(req.model),
      ) ??
      this.pools[0];

    const candidates = this.shards.filter((s) => {
      const inPool = pool ? pool.shard_ids.includes(s.shard_id) : true;
      const hasModel = s.model_evidence.some((m) => m.model_id === req.model);
      return s.healthy && inPool && (hasModel || s.model_evidence.length > 0);
    });

    const matchedByModel =
      candidates.find((s) =>
        s.model_evidence.some((m) => m.model_id === req.model),
      ) ??
      this.shards.find((s) =>
        s.model_evidence.some((m) => m.model_id === req.model),
      ) ??
      this.shards[0];

    return {
      shard: matchedByModel,
      poolId: pool?.pool_id ?? "pool_default",
    };
  }

  buildSynthesizedResponse(prompt: string, model: string, shard: ShardRecord, poolId: string): string {
    const lower = prompt.toLowerCase();
    if (lower.includes("leastloaded") || lower.includes("routing") || lower.includes("pool")) {
      return `### Federated Routing Analysis (\`${model}\` via \`${shard.shard_id}\`)

In **GALXAI**, incoming runs are evaluated by the \`FederationRouter\` before any provider credential is decrypted from the AES-256-GCM vault:

1. **Pool Resolution (\`${poolId}\`)**: Required capabilities are merged from both the \`WorkloadPool\` and the \`RunSubmissionRequest\`, ensuring strict capability evidence matching.
2. **Selection Policy**:
   - \`LeastLoaded\`: Selects the healthy shard with the lowest \`active_leases / max_concurrency\` ratio, preventing head-of-line blocking during burst traffic.
   - \`ProviderPreference\`: Enforces ordered failover across providers (e.g., \`Anthropic → OpenAI → Gemini\`) while respecting pool concurrency caps.
3. **Lease Acquisition**: A durable \`Lease\` is recorded in the D1 ledger prior to dispatch, guaranteeing bounded concurrency and clean release on completion or fault.

\`\`\`rust
// Lease-guarded dispatch flow
let lease = fabric.router.acquire_lease(&pool_id, &model, &caps)?;
let stream = fabric.providers.dispatch_stream(&lease.shard_id, &req).await?;
\`\`\``;
    }

    if (lower.includes("r2") || lower.includes("replay") || lower.includes("sse") || lower.includes("manifest")) {
      return `### Durable SSE Replay & R2 Integrity (\`${shard.provider}\`)

GALXAI separates **ephemeral token transport** from **durable event persistence**:

- **Segmented Persistence**: Every SSE frame (\`queued\`, \`lease_acquired\`, \`token\`, \`completed\`) is assigned a monotonically increasing \`id\` and appended to R2 event segments.
- **Resumable \`Last-Event-ID\`**: Clients reconnecting to \`GET /v1/runs/:run_id/events\` with a \`Last-Event-ID\` header receive only unseen events, eliminating duplicate token rendering.
- **Manifest Verification**: Upon settlement, \`R2ObjectStore\` writes a canonical \`RunManifest\` containing the SHA-256 checksum of the final output and exact token attribution.

This guarantees zero lost tokens even if a worker or browser tab disconnects mid-stream.`;
    }

    if (lower.includes("joyride") || lower.includes("cache") || lower.includes("single-flight")) {
      return `### JoyRide Cache & Single-Flight Coalescing

JoyRide sits on the hot path inside \`HeavensFabric\` to eliminate redundant inference spend:

- **Scoped Isolation**: Cache keys bind \`tenant_id\`, \`workspace_fingerprint\`, and \`approval_boundary_id\`, making cross-tenant cache leakage structurally impossible.
- **Single-Flight Coordinator**: Concurrent identical requests coalesce onto a single in-flight execution, sharing the resulting stream without duplicate provider calls.
- **Deterministic Invalidation**: Calling \`POST /v1/cache/invalidate\` purges targeted \`JoyRideCacheKind\` entries immediately while preserving audit metrics.`;
    }

    return `### Execution Summary — \`${model}\`

Routed through **\`${poolId}\`** onto **\`${shard.shard_id}\`** (${shard.provider}) with verified capability evidence.

**Prompt evaluated:**
> ${prompt.trim()}

**Fabric Observations:**
- **Tenant Isolation**: Authored and scoped to \`tenant_A\` with encrypted credential lookup.
- **Durable Execution**: Event stream persisted to R2 segments with SHA-256 manifest verification.
- **Efficiency**: JoyRide cache checked prior to dispatch; token usage attributed to \`${shard.shard_id}\`.

You can inspect the raw **SSE Events**, **R2 Manifest**, and **Federation Trace** in the inspector panel on the right.`;
  }
}

const simulator = new LocalFabricSimulator();

export class GalxaiClient {
  private settings: AppSettings;

  constructor(settings: AppSettings) {
    this.settings = settings;
  }

  updateSettings(settings: AppSettings) {
    this.settings = settings;
  }

  private headers(extra?: Record<string, string>): Record<string, string> {
    return {
      "Content-Type": "application/json",
      Authorization: `Bearer ${this.settings.bearerToken}`,
      ...extra,
    };
  }

  private url(path: string): string {
    const base = this.settings.apiBaseUrl.trim().replace(/\/$/, "");
    if (!base) return path; // uses Vite proxy /v1/*
    return `${base}${path}`;
  }

  private async tryLive<T>(path: string, init?: RequestInit): Promise<T | null> {
    if (this.settings.connectionMode === "simulation") {
      return null;
    }
    try {
      const res = await fetch(this.url(path), {
        ...init,
        headers: {
          ...this.headers(),
          ...(init?.headers as Record<string, string> | undefined),
        },
        signal: AbortSignal.timeout(2500),
      });
      if (!res.ok) {
        if (this.settings.connectionMode === "live") {
          const text = await res.text();
          throw new Error(`HTTP ${res.status}: ${text}`);
        }
        return null;
      }
      return (await res.json()) as T;
    } catch (err) {
      if (this.settings.connectionMode === "live") {
        throw err;
      }
      return null;
    }
  }

  async checkConnection(): Promise<{ mode: "live" | "simulation"; message: string }> {
    if (this.settings.connectionMode === "simulation") {
      return { mode: "simulation", message: "Running in Local Fabric Simulation mode." };
    }
    try {
      const res = await fetch(this.url("/v1/shards"), {
        headers: this.headers(),
        signal: AbortSignal.timeout(2000),
      });
      if (res.ok) {
        return { mode: "live", message: "Connected to live GALXAI HTTP API." };
      }
      return {
        mode: "simulation",
        message: `Live API returned ${res.status}; using Local Fabric Simulation.`,
      };
    } catch {
      return {
        mode: "simulation",
        message: "Live API unreachable; using Local Fabric Simulation.",
      };
    }
  }

  async listShards(): Promise<ShardRecord[]> {
    const live = await this.tryLive<ShardRecord[]>("/v1/shards");
    return live ?? [...simulator.shards];
  }

  async registerShard(req: ShardRegistrationRequest): Promise<ShardRecord> {
    const live = await this.tryLive<ShardRecord>("/v1/shards", {
      method: "POST",
      body: JSON.stringify(req),
    });
    if (live) return live;

    const record: ShardRecord = {
      shard_id: req.shard_id,
      tenant_id: this.settings.tenantId,
      provider: req.provider,
      max_concurrency: req.max_concurrency,
      active_leases: 0,
      healthy: true,
      model_evidence: req.model_evidence,
      created_at: new Date().toISOString(),
    };
    simulator.shards = [record, ...simulator.shards.filter((s) => s.shard_id !== record.shard_id)];
    return record;
  }

  async listPools(): Promise<WorkloadPool[]> {
    const live = await this.tryLive<WorkloadPool[]>("/v1/pools");
    return live ?? [...simulator.pools];
  }

  async registerPool(req: PoolRegistrationRequest): Promise<WorkloadPool> {
    const live = await this.tryLive<WorkloadPool>("/v1/pools", {
      method: "POST",
      body: JSON.stringify(req),
    });
    if (live) return live;

    const pool: WorkloadPool = {
      ...req,
      tenant_id: this.settings.tenantId,
    };
    simulator.pools = [pool, ...simulator.pools.filter((p) => p.pool_id !== pool.pool_id)];
    return pool;
  }

  async getCacheStats(): Promise<CacheStatsResponse> {
    const live = await this.tryLive<CacheStatsResponse>("/v1/cache/stats");
    return live ?? structuredClone(simulator.cacheStats);
  }

  async invalidateCache(): Promise<{ invalidated: number }> {
    const live = await this.tryLive<{ invalidated: number }>("/v1/cache/invalidate", {
      method: "POST",
      body: JSON.stringify({}),
    });
    if (live) return live;
    const count = simulator.cacheStats.cache.entries;
    simulator.cacheStats.cache.entries = 0;
    simulator.promptCache.clear();
    return { invalidated: count };
  }

  async listUsage(): Promise<UsageAttribution[]> {
    const live = await this.tryLive<UsageAttribution[]>("/v1/usage");
    return live ?? [...simulator.usages];
  }

  async compressPayload(text: string): Promise<CompressionResult> {
    const live = await this.tryLive<CompressionResult>("/v1/compress", {
      method: "POST",
      body: JSON.stringify({ text }),
    });
    if (live) return live;

    const compressed = text
      .replace(/\s+/g, " ")
      .replace(/\b(the|actually|basically|really|very|that)\b/gi, "")
      .replace(/\s{2,}/g, " ")
      .trim();

    const saved = Math.max(1, Math.round((text.length - compressed.length) / 4));
    return {
      original_chars: text.length,
      compressed_chars: compressed.length,
      estimated_tokens_saved: saved,
      compressed_text: compressed,
    };
  }

  async storeCasBlob(content: string): Promise<CasBlob> {
    const hash = await sha256Hex(content);
    const live = await this.tryLive<CasBlob>("/v1/cas", {
      method: "POST",
      body: JSON.stringify({ content }),
    });
    if (live) return live;

    const blob: CasBlob = {
      hash,
      size_bytes: new TextEncoder().encode(content).byteLength,
      content_preview: content.slice(0, 240),
      created_at: new Date().toISOString(),
    };
    simulator.casBlobs.set(hash, blob);
    simulator.cacheStats.efficiency.cas_dedup_bytes += blob.size_bytes;
    return blob;
  }

  listLocalCasBlobs(): CasBlob[] {
    return Array.from(simulator.casBlobs.values());
  }

  async executeRun(
    req: RunSubmissionRequest,
    callbacks: StreamCallbacks,
  ): Promise<RunSessionItem> {
    const runId = `run_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 6)}`;
    const promptText = req.input[req.input.length - 1]?.content ?? "";
    const { shard, poolId } = simulator.selectShard(req);
    const createdAt = new Date().toISOString();

    const emit = (id: number, event: string, data: Record<string, unknown>) => {
      callbacks.onEvent({
        id,
        event,
        data,
        created_at: new Date().toISOString(),
      });
    };

    const session: RunSessionItem = {
      run_id: runId,
      title: promptText.slice(0, 56) + (promptText.length > 56 ? "…" : ""),
      prompt: promptText,
      model: req.model,
      pool_id: poolId,
      required_capabilities: req.required_capabilities,
      status: "Queued",
      provider: shard.provider,
      shard_id: shard.shard_id,
      output_text: "",
      events: [],
      created_at: createdAt,
    };

    // Check live API first if enabled
    let liveSubmitted: {
      run_id: string;
      events_url?: string;
      result_url?: string;
    } | null = null;
    try {
      liveSubmitted = await this.tryLive<{
        run_id: string;
        events_url?: string;
        result_url?: string;
      }>("/v1/runs", {
        method: "POST",
        body: JSON.stringify(req),
      });

      if (liveSubmitted) {
        session.run_id = liveSubmitted.run_id;
        return await this.consumeLiveRun(session, req, callbacks);
      }
    } catch (err) {
      const message =
        err instanceof Error ? err.message : "Failed to submit run to GALXAI API.";
      session.status = "Failed";
      callbacks.onError(message);
      return session;
    }

    // Run smooth progressive SSE stream
    const cacheKey = `${req.model}:${poolId}:${promptText.trim()}`;
    const cachedText = simulator.promptCache.get(cacheKey);
    const cacheHit = Boolean(cachedText);

    const fullText =
      cachedText ??
      simulator.buildSynthesizedResponse(promptText, req.model, shard, poolId);

    const startedAt = performance.now();

    emit(1, "run.queued", {
      run_id: session.run_id,
      tenant_id: this.settings.tenantId,
      model: req.model,
      pool_id: poolId,
    });

    await sleep(160);
    shard.active_leases = Math.min(shard.max_concurrency, shard.active_leases + 1);
    emit(2, "lease.acquired", {
      shard_id: shard.shard_id,
      provider: shard.provider,
      pool_id: poolId,
      cache_hit: cacheHit,
    });

    if (cacheHit) {
      simulator.cacheStats.cache.hits += 1;
      simulator.cacheStats.cache.tokens_saved += Math.round(fullText.length / 4);
      emit(3, "joyride.cache_hit", {
        key_prefix: cacheKey.slice(0, 24),
        tokens_saved: Math.round(fullText.length / 4),
      });
    } else {
      simulator.cacheStats.cache.misses += 1;
      simulator.cacheStats.cache.entries += 1;
      simulator.promptCache.set(cacheKey, fullText);
    }

    await sleep(140);

    // Stream tokens in realistic chunks
    const words = fullText.split(/(\s+)/);
    let accumulated = "";
    let eventId = 4;
    const chunkSize = cacheHit ? 8 : 3;

    for (let i = 0; i < words.length; i += chunkSize) {
      const delta = words.slice(i, i + chunkSize).join("");
      accumulated += delta;
      callbacks.onToken(delta, accumulated);
      if (i % (chunkSize * 4) === 0) {
        emit(eventId++, "token.delta", {
          delta_chars: delta.length,
          total_chars: accumulated.length,
        });
      }
      await sleep(cacheHit ? 12 : 24);
    }

    shard.active_leases = Math.max(0, shard.active_leases - 1);
    const latencyMs = Math.round(performance.now() - startedAt);
    const promptTokens = Math.max(12, Math.round(promptText.length / 3.8));
    const completionTokens = Math.max(24, Math.round(fullText.length / 4));
    const usage = {
      prompt_tokens: promptTokens,
      completion_tokens: completionTokens,
      total_tokens: promptTokens + completionTokens,
    };

    const checksum = await sha256Hex(fullText);

    const result: ExecutionResult = {
      run_id: session.run_id,
      model: req.model,
      provider: shard.provider as ProviderKind,
      shard_id: shard.shard_id,
      pool_id: poolId,
      output_text: fullText,
      usage,
      latency_ms: latencyMs,
      cache_hit: cacheHit,
    };

    const manifest: RunManifest = {
      run_id: session.run_id,
      tenant_id: this.settings.tenantId,
      model: req.model,
      provider: shard.provider as ProviderKind,
      shard_id: shard.shard_id,
      pool_id: poolId,
      result_checksum_sha256: checksum,
      usage,
      created_at: new Date().toISOString(),
    };

    simulator.usages.unshift({
      run_id: session.run_id,
      tenant_id: this.settings.tenantId,
      shard_id: shard.shard_id,
      provider: shard.provider,
      model: req.model,
      prompt_tokens: usage.prompt_tokens,
      completion_tokens: usage.completion_tokens,
      total_tokens: usage.total_tokens,
      recorded_at: new Date().toISOString(),
    });

    emit(eventId, "run.settled", {
      status: "Succeeded",
      checksum_sha256: checksum,
      total_tokens: usage.total_tokens,
      latency_ms: latencyMs,
    });

    callbacks.onComplete(result, manifest);

    session.status = "Succeeded";
    session.output_text = fullText;
    session.result = result;
    session.manifest = manifest;
    return session;
  }

  private async consumeLiveRun(
    session: RunSessionItem,
    req: RunSubmissionRequest,
    callbacks: StreamCallbacks,
  ): Promise<RunSessionItem> {
    const startedAt = performance.now();
    let lastEventId = 0;
    let accumulated = "";
    let settled = false;

    for (let attempt = 0; attempt < 20 && !settled; attempt++) {
      const res = await fetch(this.url(`/v1/runs/${session.run_id}/events`), {
        headers: this.headers(
          lastEventId > 0 ? { "Last-Event-ID": String(lastEventId) } : undefined,
        ),
        signal: AbortSignal.timeout(5000),
      });
      if (!res.ok) {
        throw new Error(`SSE stream failed with HTTP ${res.status}`);
      }
      const text = await res.text();
      const parsed = parseSseFrames(text);
      for (const frame of parsed) {
        if (frame.id <= lastEventId) continue;
        lastEventId = frame.id;
        session.events.push(frame);
        callbacks.onEvent(frame);
        const delta =
          typeof frame.data.delta === "string"
            ? frame.data.delta
            : typeof frame.data.token === "string"
              ? frame.data.token
              : "";
        if (delta) {
          accumulated += delta;
          callbacks.onToken(delta, accumulated);
        }
        if (
          frame.event === "run.settled" ||
          frame.event === "completed" ||
          frame.event === "run.completed"
        ) {
          settled = true;
        }
      }

      if (!settled) {
        const statusRes = await this.tryLive<{ status?: string; run_status?: string }>(
          `/v1/runs/${session.run_id}`,
        );
        const st = statusRes?.status ?? statusRes?.run_status;
        if (st === "Succeeded" || st === "Completed") {
          settled = true;
        } else if (st === "Failed") {
          throw new Error("Live run failed on GALXAI server.");
        } else {
          await sleep(120);
        }
      }
    }

    const resultRes = await this.tryLive<ExecutionResult>(
      `/v1/runs/${session.run_id}/result`,
    );
    const manifestRes = await this.tryLive<RunManifest>(
      `/v1/runs/${session.run_id}/manifest`,
    );

    const finalText = resultRes?.output_text ?? accumulated;
    const result: ExecutionResult = resultRes ?? {
      run_id: session.run_id,
      model: req.model,
      provider: "OpenAI",
      shard_id: "live_shard",
      pool_id: req.pool_id ?? "live_pool",
      output_text: finalText,
      usage: {
        prompt_tokens: Math.max(1, Math.round(session.prompt.length / 4)),
        completion_tokens: Math.max(1, Math.round(finalText.length / 4)),
        total_tokens:
          Math.max(1, Math.round(session.prompt.length / 4)) +
          Math.max(1, Math.round(finalText.length / 4)),
      },
      latency_ms: Math.round(performance.now() - startedAt),
      cache_hit: false,
    };
    const manifest: RunManifest = manifestRes ?? {
      run_id: session.run_id,
      tenant_id: this.settings.tenantId,
      model: result.model,
      provider: result.provider,
      shard_id: result.shard_id,
      pool_id: result.pool_id,
      result_checksum_sha256: await sha256Hex(finalText),
      usage: result.usage,
      created_at: new Date().toISOString(),
    };

    session.status = "Succeeded";
    session.output_text = finalText;
    session.result = result;
    session.manifest = manifest;
    callbacks.onComplete(result, manifest);
    return session;
  }
}

export function parseSseFrames(raw: string): RunEvent[] {
  const blocks = raw.split(/\n\n+/);
  const events: RunEvent[] = [];
  for (const block of blocks) {
    const trimmed = block.trim();
    if (!trimmed) continue;
    let id = events.length + 1;
    let event = "message";
    let dataStr = "{}";
    for (const line of trimmed.split("\n")) {
      if (line.startsWith("id:")) {
        const parsedId = Number(line.slice(3).trim());
        if (Number.isFinite(parsedId)) id = parsedId;
      } else if (line.startsWith("event:")) {
        event = line.slice(6).trim();
      } else if (line.startsWith("data:")) {
        dataStr = line.slice(5).trim();
      }
    }
    let data: Record<string, unknown> = {};
    try {
      const parsed = JSON.parse(dataStr);
      data = typeof parsed === "object" && parsed !== null ? parsed : { value: parsed };
    } catch {
      data = { raw: dataStr };
    }
    events.push({
      id,
      event,
      data,
      created_at: new Date().toISOString(),
    });
  }
  return events;
}

function sleep(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

