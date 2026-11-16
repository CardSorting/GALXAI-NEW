// [LAYER: UI]
import { sha256Hex } from "./utils.ts";
import type {
  AppFile,
  AppSettings,
  CacheStatsResponse,
  CasBlob,
  CmsAppRecord,
  CmsChatMessage,
  CmsChatThread,
  CmsPageOverlay,
  CmsSiteAnalytics,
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
import { LocalFabricSimulator } from "./local-fabric-simulator.ts";

const simulator = new LocalFabricSimulator();

function toWireCapabilities(caps: string[]): string[] {
  const map: Record<string, string> = {
    Reasoning: "reasoning",
    LowLatency: "low_latency",
    ToolsAndCode: "tools_and_code",
    Streaming: "streaming",
    Vision: "vision",
  };
  return Array.from(new Set(caps.map((c) => map[c]).filter(Boolean)));
}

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

  private shouldTryLive(): boolean {
    if (this.settings.connectionMode === "simulation") return false;
    if (this.settings.connectionMode === "live") return true;
    return typeof window !== "undefined" || Boolean(this.settings.apiBaseUrl.trim());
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
      // In auto mode, skip /v1/runs when backend reports 0 registered shards so prompt
      // prototyping doesn't emit spurious 422 unsupported_capability console errors.
      let skipUnprovisionedLiveRun = false;
      if (this.settings.connectionMode === "auto") {
        const shards = await this.tryLive<ShardRecord[]>("/v1/shards");
        if (Array.isArray(shards) && shards.length === 0) {
          skipUnprovisionedLiveRun = true;
        }
      }
      liveSubmitted = skipUnprovisionedLiveRun
        ? null
        : await this.tryLive<{
            run_id: string;
            events_url?: string;
            result_url?: string;
          }>("/v1/runs", {
            method: "POST",
            body: JSON.stringify({
              ...req,
              required_capabilities: toWireCapabilities(req.required_capabilities),
            }),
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

  // --- Multi-Tenant HEAV3NS-PRESS & HEAV3NS-MICRO CMS Bridge ---

  private async fetchCmsOrFallback<T>(
    path: string,
    init: RequestInit | undefined,
    fallback: () => Promise<T> | T,
  ): Promise<T> {
    if (this.shouldTryLive()) {
      try {
        const res = await fetch(this.url(path), {
          ...init,
          headers: {
            ...this.headers(),
            ...(init?.headers as Record<string, string> | undefined),
          },
          signal: AbortSignal.timeout(3000),
        });
        const ct = res.headers.get("content-type") ?? "";
        if (res.ok) {
          if (res.status === 204) return undefined as T;
          if (!ct.includes("application/json")) {
            if (this.settings.connectionMode === "auto") return await fallback();
            throw new Error(`Expected JSON from live API (${res.status})`);
          }
          return (await res.json()) as T;
        }
        const errBody = ct.includes("application/json")
          ? await res.json().catch(() => null)
          : null;
        const msg = errBody?.error?.message;
        if (this.settings.connectionMode === "auto" && !msg && res.status >= 500) {
          return await fallback();
        }
        throw new Error(msg ?? `CMS request failed (${res.status})`);
      } catch (err) {
        if (
          this.settings.connectionMode === "auto" &&
          err instanceof Error &&
          (err.name === "TypeError" ||
            err.name === "SyntaxError" ||
            err.name === "TimeoutError" ||
            err.name === "AbortError")
        ) {
          return await fallback();
        }
        throw err;
      }
    }
    return await fallback();
  }

  async listCmsApps(): Promise<CmsAppRecord[]> {
    return this.fetchCmsOrFallback("/v1/cms/apps", undefined, () =>
      Array.from(simulator.cmsApps.values()).filter(
        (a) => a.tenant_id === this.settings.tenantId,
      ),
    );
  }

  async createCmsApp(req: {
    app_id?: string;
    name: string;
    description: string;
    model: string;
    pool_id?: string | null;
    files: AppFile[];
    pages: CmsPageOverlay[];
  }): Promise<CmsAppRecord> {
    return this.fetchCmsOrFallback(
      "/v1/cms/apps",
      { method: "POST", body: JSON.stringify(req) },
      () => {
        const now = new Date().toISOString();
        const record: CmsAppRecord = {
          app_id: req.app_id ?? `cms_${Math.random().toString(36).slice(2, 10)}`,
          tenant_id: this.settings.tenantId,
          name: req.name,
          description: req.description,
          model: req.model,
          pool_id: req.pool_id ?? null,
          files: req.files,
          pages: req.pages,
          micro_revision: 1,
          published: null,
          created_at: now,
          updated_at: now,
        };
        simulator.cmsApps.set(`${record.tenant_id}:${record.app_id}`, record);
        return record;
      },
    );
  }

  async applyMicroUpdate(
    appId: string,
    req: { summary?: string; files?: AppFile[]; pages?: CmsPageOverlay[] },
  ): Promise<CmsAppRecord> {
    // Strip immutable HEAV3NS-PRESS core manifests before pushing HEAV3NS-MICRO overlays
    const microFiles = req.files?.filter(
      (f) => f.path !== "press.runtime.json" && f.layer !== "press-core",
    );
    const wirePayload = {
      ...req,
      ...(microFiles ? { files: microFiles } : {}),
    };
    return this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/micro`,
      { method: "POST", body: JSON.stringify(wirePayload) },
      () => {
        const key = `${this.settings.tenantId}:${appId}`;
        const existing = simulator.cmsApps.get(key);
        if (!existing) throw new Error(`CMS app '${appId}' not found`);
        const coreFiles = existing.files.filter(
          (f) => f.path === "press.runtime.json" || f.layer === "press-core",
        );
        const nextFiles =
          microFiles && microFiles.length > 0
            ? [...coreFiles, ...microFiles]
            : existing.files;
        const next: CmsAppRecord = {
          ...existing,
          description: req.summary ?? existing.description,
          files: nextFiles,
          pages: req.pages && req.pages.length > 0 ? req.pages : existing.pages,
          micro_revision: existing.micro_revision + 1,
          updated_at: new Date().toISOString(),
        };
        simulator.cmsApps.set(key, next);
        return next;
      },
    );
  }

  async publishCmsApp(
    appId: string,
    req: {
      slug: string;
      visibility: "public" | "workspace" | "private";
      custom_domain?: string;
    },
  ): Promise<CmsAppRecord> {
    return this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/publish`,
      {
        method: "POST",
        body: JSON.stringify({
          publish_target: "heav3ns-press",
          slug: req.slug,
          visibility: req.visibility,
          custom_domain: req.custom_domain ?? null,
        }),
      },
      async () => simulator.simulatePublishCmsApp(this.settings.tenantId, appId, req),
    );
  }

  async unpublishCmsApp(appId: string): Promise<CmsAppRecord> {
    return this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/publish`,
      { method: "DELETE" },
      () => {
        const key = `${this.settings.tenantId}:${appId}`;
        const existing = simulator.cmsApps.get(key);
        if (!existing) throw new Error(`CMS app '${appId}' not found`);
        const next: CmsAppRecord = {
          ...existing,
          published: null,
          updated_at: new Date().toISOString(),
        };
        simulator.cmsApps.set(key, next);
        return next;
      },
    );
  }

  async getCmsAnalytics(appId: string): Promise<CmsSiteAnalytics> {
    return this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/analytics`,
      { method: "GET" },
      () => ({
        app_id: appId,
        slug: appId,
        total_visits: 0,
        unique_visitors: 0,
        bio_visits: 0,
        total_link_clicks: 0,
        page_views: {},
        link_clicks: {},
        daily_visits: [],
        referrer_counts: {},
        updated_at: new Date().toISOString(),
      }),
    );
  }

  async listOwnerChatThreads(appId: string): Promise<CmsChatThread[]> {
    return this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads`,
      { method: "GET" },
      () => [],
    );
  }

  async getOwnerChatThread(
    appId: string,
    threadId: string,
  ): Promise<{ thread: CmsChatThread; messages: CmsChatMessage[] }> {
    return this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}`,
      { method: "GET" },
      () => {
        throw new Error("Chat thread unavailable in offline simulation mode");
      },
    );
  }

  async replyToOwnerChatThread(
    appId: string,
    threadId: string,
    body: string,
    senderName?: string,
    isInternal?: boolean,
  ): Promise<{ thread: CmsChatThread; message: CmsChatMessage }> {
    return this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/reply`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          body,
          sender_name: senderName,
          is_internal: isInternal ?? false,
        }),
      },
      () => {
        throw new Error("Owner chat reply unavailable in offline simulation mode");
      },
    );
  }

  async setOwnerChatThreadStatus(
    appId: string,
    threadId: string,
    status: "open" | "resolved",
  ): Promise<CmsChatThread> {
    return this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/status`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ status }),
      },
      () => {
        throw new Error("Status update unavailable offline");
      },
    );
  }

  async setOwnerChatThreadTags(
    appId: string,
    threadId: string,
    tags: string[],
  ): Promise<CmsChatThread> {
    return this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/tags`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ tags }),
      },
      () => {
        throw new Error("Tag update unavailable offline");
      },
    );
  }

  async suggestOwnerChatReply(
    appId: string,
    threadId: string,
  ): Promise<{ suggested_reply: string; referenced_pages: string[] }> {
    return this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/suggest`,
      { method: "POST" },
      () => ({ suggested_reply: "", referenced_pages: [] }),
    );
  }

  async markOwnerChatThreadSeen(appId: string, threadId: string): Promise<void> {
    await this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/seen`,
      { method: "POST" },
      () => undefined,
    ).catch(() => undefined);
  }

  async sendOwnerTyping(
    appId: string,
    threadId: string,
    isTyping: boolean,
  ): Promise<void> {
    await this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/typing`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ is_typing: isTyping }),
      },
      () => undefined,
    ).catch(() => undefined);
  }

  async setOwnerChatPresence(appId: string, online: boolean): Promise<void> {
    await this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/presence`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ online }),
      },
      () => undefined,
    ).catch(() => undefined);
  }

  subscribeOwnerChatEvents(
    appId: string,
    onEvent: (eventName: string, data: unknown) => void,
  ): () => void {
    const controller = new AbortController();
    const url = this.url(`/v1/cms/apps/${encodeURIComponent(appId)}/chat/events`);
    void (async () => {
      try {
        const res = await fetch(url, {
          headers: this.headers(),
          signal: controller.signal,
        });
        if (!res.ok || !res.body) return;
        const reader = res.body.getReader();
        const decoder = new TextDecoder();
        let buffer = "";
        while (true) {
          const { done, value } = await reader.read();
          if (done) break;
          buffer += decoder.decode(value, { stream: true });
          const frames = buffer.split(/\n\n/);
          buffer = frames.pop() ?? "";
          for (const frame of frames) {
            let evName = "message";
            const dataLines: string[] = [];
            for (const line of frame.split("\n")) {
              if (line.startsWith("event:")) evName = line.slice(6).trim();
              else if (line.startsWith("data:")) dataLines.push(line.slice(5).trim());
            }
            if (dataLines.length > 0) {
              try {
                onEvent(evName, JSON.parse(dataLines.join("\n")));
              } catch {
                // ignore keepalive / non-JSON frame
              }
            }
          }
        }
      } catch {
        // Ignore abort / offline disconnect
      }
    })();
    return () => controller.abort();
  }

  async deleteCmsApp(appId: string): Promise<void> {
    return this.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}`,
      { method: "DELETE" },
      () => {
        simulator.cmsApps.delete(`${this.settings.tenantId}:${appId}`);
      },
    );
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

