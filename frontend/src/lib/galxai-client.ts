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
import { getSimulatorForTenant, type LocalFabricSimulator } from "./local-fabric-simulator.ts";
import { CmsClientOps } from "./cms-client.ts";
import { CmsThemeClientOps } from "./cms-theme-client.ts";
import {
  fromWireProvider,
  normalizeWireCacheStats,
  normalizeWireCasBlob,
  normalizeWireCompression,
  normalizeWirePool,
  normalizeWireShard,
  normalizeWireUsage,
  parseSseFrames,
  readSseStream,
  toWireCapabilities,
  toWirePoolRegistration,
  toWireProvider,
  toWireShardRegistration,
} from "./galxai-wire.ts";

export { parseSseFrames };

export class GalxaiClient {
  private settings: AppSettings;
  private readonly cms: CmsClientOps;
  readonly themes: CmsThemeClientOps;

  private sim(): LocalFabricSimulator {
    return getSimulatorForTenant(this.settings.tenantId);
  }

  constructor(settings: AppSettings) {
    this.settings = settings;
    const adapter = {
      settings: () => this.settings,
      url: (p: string) => this.url(p),
      headers: (e?: Record<string, string>) => this.headers(e),
      fetchCmsOrFallback: <T,>(
        p: string,
        init: RequestInit | undefined,
        fb: () => T | Promise<T>,
      ) => this.fetchCmsOrFallback(p, init, fb),
      simulator: () => this.sim(),
    };
    this.cms = new CmsClientOps(adapter);
    this.themes = new CmsThemeClientOps(adapter);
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
    const live = await this.tryLive<unknown[]>("/v1/shards");
    return live ? live.map(normalizeWireShard) : [...this.sim().shards];
  }

  async registerShard(req: ShardRegistrationRequest): Promise<ShardRecord> {
    const live = await this.tryLive<unknown>("/v1/shards", {
      method: "POST",
      body: JSON.stringify(toWireShardRegistration(req)),
    });
    if (live) return normalizeWireShard(live);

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
    this.sim().shards = [record, ...this.sim().shards.filter((s) => s.shard_id !== record.shard_id)];
    return record;
  }

  async listPools(): Promise<WorkloadPool[]> {
    const live = await this.tryLive<unknown[]>("/v1/pools");
    return live ? live.map(normalizeWirePool) : [...this.sim().pools];
  }

  async registerPool(req: PoolRegistrationRequest): Promise<WorkloadPool> {
    const live = await this.tryLive<unknown>("/v1/pools", {
      method: "POST",
      body: JSON.stringify(toWirePoolRegistration(req)),
    });
    if (live) return normalizeWirePool(live);

    const pool: WorkloadPool = {
      ...req,
      tenant_id: this.settings.tenantId,
    };
    this.sim().pools = [pool, ...this.sim().pools.filter((p) => p.pool_id !== pool.pool_id)];
    return pool;
  }

  async getCacheStats(): Promise<CacheStatsResponse> {
    const live = await this.tryLive<unknown>("/v1/cache/stats");
    return live ? normalizeWireCacheStats(live) : structuredClone(this.sim().cacheStats);
  }

  async invalidateCache(): Promise<{ invalidated: number }> {
    const live = await this.tryLive<{ invalidated?: number; invalidated_count?: number }>(
      "/v1/cache/invalidate",
      {
        method: "POST",
        body: JSON.stringify({}),
      },
    );
    if (live) {
      return { invalidated: Number(live.invalidated ?? live.invalidated_count ?? 0) };
    }
    const count = this.sim().cacheStats.cache.entries;
    this.sim().cacheStats.cache.entries = 0;
    this.sim().promptCache.clear();
    return { invalidated: count };
  }

  async listUsage(): Promise<UsageAttribution[]> {
    const live = await this.tryLive<unknown[]>("/v1/usage");
    return live ? live.map(normalizeWireUsage) : [...this.sim().usages];
  }

  async compressPayload(text: string): Promise<CompressionResult> {
    const live = await this.tryLive<unknown>("/v1/compress", {
      method: "POST",
      body: JSON.stringify([{ role: "user", content: text }]),
    });
    if (live) return normalizeWireCompression(live, text);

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
    const live = await this.tryLive<unknown>("/v1/cas", {
      method: "POST",
      headers: {
        "Content-Type": "text/plain; charset=utf-8",
        "X-Content-Sha256": hash,
      },
      body: content,
    });
    if (live) {
      const normalized = normalizeWireCasBlob(live, content, hash);
      this.sim().casBlobs.set(normalized.hash, normalized);
      return normalized;
    }

    const blob: CasBlob = {
      hash,
      size_bytes: new TextEncoder().encode(content).byteLength,
      content_preview: content.slice(0, 240),
      created_at: new Date().toISOString(),
    };
    this.sim().casBlobs.set(hash, blob);
    this.sim().cacheStats.efficiency.cas_dedup_bytes += blob.size_bytes;
    return blob;
  }

  listLocalCasBlobs(): CasBlob[] {
    return Array.from(this.sim().casBlobs.values());
  }

  async executeRun(
    req: RunSubmissionRequest,
    callbacks: StreamCallbacks,
  ): Promise<RunSessionItem> {
    const runId = `run_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 6)}`;
    const promptText = req.input[req.input.length - 1]?.content ?? "";
    const { shard, poolId } = this.sim().selectShard(req);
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
              ...(req.provider ? { provider: toWireProvider(req.provider) } : {}),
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
    const cachedText = this.sim().promptCache.get(cacheKey);
    const cacheHit = Boolean(cachedText);

    const fullText =
      cachedText ??
      this.sim().buildSynthesizedResponse(promptText, req.model, shard, poolId);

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
      this.sim().cacheStats.cache.hits += 1;
      this.sim().cacheStats.cache.tokens_saved += Math.round(fullText.length / 4);
      emit(3, "joyride.cache_hit", {
        key_prefix: cacheKey.slice(0, 24),
        tokens_saved: Math.round(fullText.length / 4),
      });
    } else {
      this.sim().cacheStats.cache.misses += 1;
      this.sim().cacheStats.cache.entries += 1;
      this.sim().promptCache.set(cacheKey, fullText);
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

    this.sim().usages.unshift({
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
      const ac = new AbortController();
      const timeoutId = setTimeout(() => ac.abort(new Error("SSE stream timeout after 45000ms")), 45_000);
      let streamErr: unknown = null;
      try {
        const res = await fetch(this.url(`/v1/runs/${session.run_id}/events`), {
          headers: this.headers(
            lastEventId > 0 ? { "Last-Event-ID": String(lastEventId) } : undefined,
          ),
          signal: ac.signal,
        });
        if (!res.ok) {
          throw new Error(`SSE stream failed with HTTP ${res.status}`);
        }
        await readSseStream(
          res,
          (frame) => {
            if (frame.id <= lastEventId) return;
            lastEventId = frame.id;
            session.events.push(frame);
            callbacks.onEvent(frame);
            const nestedData =
              frame.data.data && typeof frame.data.data === "object"
                ? (frame.data.data as Record<string, unknown>)
                : undefined;
            const delta =
              typeof frame.data.text === "string"
                ? frame.data.text
                : typeof frame.data.delta === "string"
                  ? frame.data.delta
                  : typeof frame.data.token === "string"
                    ? frame.data.token
                    : typeof nestedData?.text === "string"
                      ? nestedData.text
                      : "";
            if (delta) {
              accumulated += delta;
              callbacks.onToken(delta, accumulated);
            }
            if (frame.event === "run.failed" || frame.event === "run.unknown") {
              const errMsg =
                typeof frame.data.error === "string"
                  ? frame.data.error
                  : typeof nestedData?.error === "string"
                    ? nestedData.error
                    : "Live run failed on GALXAI server.";
              streamErr = new Error(errMsg);
              ac.abort();
              return;
            }
            if (
              frame.event === "run.settled" ||
              frame.event === "completed" ||
              frame.event === "run.completed"
            ) {
              settled = true;
              ac.abort();
            }
          },
          () => settled || streamErr !== null,
        );
      } catch (err) {
        if (!settled && streamErr === null && !ac.signal.aborted) {
          throw err;
        }
      } finally {
        clearTimeout(timeoutId);
      }
      if (streamErr) throw streamErr;

      if (!settled) {
        const statusRes = await this.tryLive<{ status?: string; run_status?: string }>(
          `/v1/runs/${session.run_id}`,
        );
        const st = String(statusRes?.status ?? statusRes?.run_status ?? "").toUpperCase();
        if (st === "SUCCEEDED" || st === "DELIVERED" || st === "COMPLETED") {
          settled = true;
        } else if (
          st === "FAILED" ||
          st === "REJECTED" ||
          st === "UNAVAILABLE" ||
          st === "UNKNOWN"
        ) {
          throw new Error(`Live run ended with status ${st} on GALXAI server.`);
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
    const rawProvider = resultRes?.provider ?? req.provider ?? "OpenAI";
    const resolvedProvider = fromWireProvider(rawProvider);
    const result: ExecutionResult = resultRes
      ? { ...resultRes, provider: resolvedProvider }
      : {
          run_id: session.run_id,
          model: req.model,
          provider: resolvedProvider,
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
    const manifest: RunManifest = manifestRes
      ? { ...manifestRes, provider: fromWireProvider(manifestRes.provider) }
      : {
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

  listCmsApps = (): Promise<CmsAppRecord[]> => this.cms.listCmsApps();

  createCmsApp = (req: {
    app_id?: string;
    name: string;
    description: string;
    model: string;
    pool_id?: string | null;
    files: AppFile[];
    pages: CmsPageOverlay[];
  }): Promise<CmsAppRecord> => this.cms.createCmsApp(req);

  applyMicroUpdate = (
    appId: string,
    req: { summary?: string; files?: AppFile[]; pages?: CmsPageOverlay[] },
  ): Promise<CmsAppRecord> => this.cms.applyMicroUpdate(appId, req);

  publishCmsApp = (
    appId: string,
    req: {
      slug: string;
      visibility: "public" | "workspace" | "private";
      custom_domain?: string;
    },
  ): Promise<CmsAppRecord> => this.cms.publishCmsApp(appId, req);

  unpublishCmsApp = (appId: string): Promise<CmsAppRecord> =>
    this.cms.unpublishCmsApp(appId);

  getCmsAnalytics = (appId: string): Promise<CmsSiteAnalytics> =>
    this.cms.getCmsAnalytics(appId);

  listOwnerChatThreads = (appId: string): Promise<CmsChatThread[]> =>
    this.cms.listOwnerChatThreads(appId);

  getOwnerChatThread = (
    appId: string,
    threadId: string,
  ): Promise<{ thread: CmsChatThread; messages: CmsChatMessage[] }> =>
    this.cms.getOwnerChatThread(appId, threadId);

  replyToOwnerChatThread = (
    appId: string,
    threadId: string,
    body: string,
    senderName?: string,
    isInternal?: boolean,
  ): Promise<{ thread: CmsChatThread; message: CmsChatMessage }> =>
    this.cms.replyToOwnerChatThread(appId, threadId, body, senderName, isInternal);

  setOwnerChatThreadStatus = (
    appId: string,
    threadId: string,
    status: "open" | "resolved",
  ): Promise<CmsChatThread> => this.cms.setOwnerChatThreadStatus(appId, threadId, status);

  setOwnerChatThreadTags = (
    appId: string,
    threadId: string,
    tags: string[],
  ): Promise<CmsChatThread> => this.cms.setOwnerChatThreadTags(appId, threadId, tags);

  suggestOwnerChatReply = (
    appId: string,
    threadId: string,
  ): Promise<{ suggested_reply: string; referenced_pages: string[] }> =>
    this.cms.suggestOwnerChatReply(appId, threadId);

  markOwnerChatThreadSeen = (appId: string, threadId: string): Promise<void> =>
    this.cms.markOwnerChatThreadSeen(appId, threadId);

  sendOwnerTyping = (
    appId: string,
    threadId: string,
    isTyping: boolean,
  ): Promise<void> => this.cms.sendOwnerTyping(appId, threadId, isTyping);

  setOwnerChatPresence = (appId: string, online: boolean): Promise<void> =>
    this.cms.setOwnerChatPresence(appId, online);

  subscribeOwnerChatEvents = (
    appId: string,
    onEvent: (eventName: string, data: unknown) => void,
  ): (() => void) => this.cms.subscribeOwnerChatEvents(appId, onEvent);

  deleteCmsApp = (appId: string): Promise<void> => this.cms.deleteCmsApp(appId);
}

function sleep(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

