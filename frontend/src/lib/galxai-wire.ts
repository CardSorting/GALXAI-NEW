// [LAYER: UI]
import type {
  CacheStatsResponse,
  Capability,
  CasBlob,
  CompressionResult,
  ModelEvidence,
  PoolRegistrationRequest,
  ProviderKind,
  RunEvent,
  SelectionPolicy,
  ShardRecord,
  ShardRegistrationRequest,
  UsageAttribution,
  WorkloadPool,
} from "@/types/galxai";

const CAP_TO_WIRE: Record<string, string> = {
  Reasoning: "reasoning",
  LowLatency: "low_latency",
  ToolsAndCode: "tools_and_code",
  Streaming: "streaming",
  Vision: "vision",
  LongContext: "long_context",
};

const CAP_FROM_WIRE: Record<string, Capability> = {
  reasoning: "Reasoning",
  Reasoning: "Reasoning",
  low_latency: "LowLatency",
  LowLatency: "LowLatency",
  tools_and_code: "ToolsAndCode",
  ToolsAndCode: "ToolsAndCode",
  streaming: "Streaming",
  Streaming: "Streaming",
  vision: "Vision",
  Vision: "Vision",
  long_context: "LongContext",
  LongContext: "LongContext",
};

export function toWireCapabilities(caps: string[]): string[] {
  return Array.from(new Set(caps.map((c) => CAP_TO_WIRE[c] ?? c.toLowerCase()).filter(Boolean)));
}

export function fromWireCapabilities(caps: unknown): Capability[] {
  if (!Array.isArray(caps)) return [];
  const out: Capability[] = [];
  for (const c of caps) {
    const mapped = typeof c === "string" ? CAP_FROM_WIRE[c] : undefined;
    if (mapped && !out.includes(mapped)) out.push(mapped);
  }
  return out;
}

export function toWireProvider(provider: ProviderKind | string): string {
  switch (String(provider).toLowerCase()) {
    case "anthropic":
      return "anthropic";
    case "gemini":
    case "google":
      return "google";
    default:
      return "openai";
  }
}

export function fromWireProvider(raw: unknown): ProviderKind {
  switch (String(raw ?? "").toLowerCase()) {
    case "anthropic":
      return "Anthropic";
    case "google":
    case "gemini":
      return "Gemini";
    case "local":
      return "Local";
    case "mock":
      return "Mock";
    default:
      return "OpenAI";
  }
}

function safeParseJson<T>(val: unknown, fallback: T): T {
  if (typeof val === "string") {
    try {
      return JSON.parse(val) as T;
    } catch {
      return fallback;
    }
  }
  return (val as T) ?? fallback;
}

export function toWireShardRegistration(req: ShardRegistrationRequest): Record<string, unknown> {
  return {
    shard_id: req.shard_id,
    provider: toWireProvider(req.provider),
    api_key: req.api_key,
    max_concurrency: req.max_concurrency,
    model_evidence: req.model_evidence.map((ev) => ({
      model_id: ev.model_id,
      capabilities: toWireCapabilities(ev.capabilities),
      verified_at: ev.verified_at,
      expires_at: ev.expires_at ?? null,
    })),
    provider_config: req.provider_config ?? {},
  };
}

export function normalizeWireShard(raw: unknown): ShardRecord {
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const rawEvidence = safeParseJson<unknown>(r.model_evidence ?? r.capabilities_json, []);
  const rawEvidenceList: unknown[] = Array.isArray(rawEvidence)
    ? rawEvidence
    : rawEvidence && typeof rawEvidence === "object"
      ? Object.values(rawEvidence as Record<string, unknown>)
      : [];

  const model_evidence: ModelEvidence[] = rawEvidenceList
    .filter((item): item is Record<string, unknown> => Boolean(item && typeof item === "object"))
    .map((ev) => ({
      model_id: String(ev.model_id ?? ""),
      capabilities: fromWireCapabilities(ev.capabilities),
      verified_at: String(ev.verified_at ?? new Date().toISOString()),
      expires_at: typeof ev.expires_at === "string" ? ev.expires_at : null,
    }));

  const rawLeases = r.active_leases;
  const active_leases = Array.isArray(rawLeases)
    ? rawLeases.length
    : typeof rawLeases === "number" && Number.isFinite(rawLeases)
      ? rawLeases
      : 0;

  const healthy =
    typeof r.healthy === "boolean"
      ? r.healthy
      : typeof r.availability === "string"
        ? r.availability.toLowerCase() === "eligible"
        : r.enabled !== undefined
          ? Boolean(r.enabled) && (!r.cooldown_until || Date.parse(String(r.cooldown_until)) <= Date.now())
          : true;

  return {
    shard_id: String(r.shard_id ?? ""),
    tenant_id: String(r.tenant_id ?? ""),
    provider: fromWireProvider(r.provider),
    max_concurrency: Number(r.max_concurrency ?? 1),
    active_leases,
    healthy,
    model_evidence,
    created_at: String(r.created_at ?? r.updated_at ?? new Date().toISOString()),
  };
}

export function toWirePoolRegistration(req: PoolRegistrationRequest): Record<string, unknown> {
  const wirePolicy: SelectionPolicy | Record<string, unknown> =
    typeof req.policy === "object" && req.policy && "ProviderPreference" in req.policy
      ? { ProviderPreference: req.policy.ProviderPreference.map(toWireProvider) }
      : req.policy;
  return {
    pool_id: req.pool_id,
    name: req.name,
    required_capabilities: toWireCapabilities(req.required_capabilities),
    supported_models: req.supported_models,
    shard_ids: req.shard_ids,
    policy: wirePolicy,
    max_pool_concurrency: req.max_pool_concurrency,
  };
}

export function normalizeWirePool(raw: unknown): WorkloadPool {
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const shardIds = safeParseJson<unknown>(r.shard_ids ?? r.shard_ids_json, []);
  const rawPolicy = safeParseJson<unknown>(r.policy ?? r.selection_policy, "LeastLoaded");
  let policy: SelectionPolicy = "LeastLoaded";
  if (rawPolicy === "RoundRobin" || rawPolicy === "LeastLoaded") {
    policy = rawPolicy;
  } else if (rawPolicy && typeof rawPolicy === "object" && "ProviderPreference" in rawPolicy) {
    const prefs = (rawPolicy as { ProviderPreference?: unknown }).ProviderPreference;
    policy = {
      ProviderPreference: Array.isArray(prefs) ? prefs.map(fromWireProvider) : ["OpenAI"],
    };
  }
  return {
    pool_id: String(r.pool_id ?? ""),
    tenant_id: String(r.tenant_id ?? ""),
    name: String(r.name ?? ""),
    required_capabilities: fromWireCapabilities(
      safeParseJson<unknown>(r.required_capabilities ?? r.required_capabilities_json, []),
    ),
    supported_models: Array.isArray(r.supported_models)
      ? r.supported_models.map(String)
      : safeParseJson<string[]>(r.supported_models_json, []),
    shard_ids: Array.isArray(shardIds) ? shardIds.map(String) : [],
    policy,
    max_pool_concurrency: Number(r.max_pool_concurrency ?? 1),
  };
}

export function normalizeWireUsage(raw: unknown): UsageAttribution {
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const nested = safeParseJson<Record<string, unknown>>(r.usage ?? r.usage_json, {});
  const prompt_tokens = Number(nested.prompt_tokens ?? r.prompt_tokens ?? 0);
  const completion_tokens = Number(nested.completion_tokens ?? r.completion_tokens ?? 0);
  const total_tokens = Number(
    nested.total_tokens ?? r.total_tokens ?? prompt_tokens + completion_tokens,
  );
  return {
    run_id: String(r.run_id ?? ""),
    tenant_id: String(r.tenant_id ?? ""),
    shard_id: String(r.shard_id ?? ""),
    provider: fromWireProvider(r.provider),
    model: String(r.model ?? ""),
    prompt_tokens,
    completion_tokens,
    total_tokens,
    recorded_at: String(r.recorded_at ?? new Date().toISOString()),
  };
}

export function normalizeWireCacheStats(raw: unknown): CacheStatsResponse {
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const c = (r.cache && typeof r.cache === "object" ? r.cache : {}) as Record<string, unknown>;
  const e = (r.efficiency && typeof r.efficiency === "object" ? r.efficiency : {}) as Record<
    string,
    unknown
  >;
  const reduced = Number(e.bytes_reduced_compression ?? 0);
  const avoided = Number(e.bytes_avoided_through_reuse ?? 0);
  return {
    cache: {
      hits: Number(c.hits ?? c.hit_count ?? 0),
      misses: Number(c.misses ?? c.miss_count ?? 0),
      entries: Number(c.entries ?? c.entry_count ?? 0),
      tokens_saved: Number(c.tokens_saved ?? e.tokens_saved ?? e.tokens_estimated_saved ?? 0),
    },
    efficiency: {
      single_flight_coalesced: Number(e.single_flight_coalesced ?? 0),
      compression_ratio_avg: Number(
        e.compression_ratio_avg ?? (reduced + avoided > 0 ? Math.min(0.95, reduced / (reduced + avoided + 1)) : 0),
      ),
      cas_dedup_bytes: Number(e.cas_dedup_bytes ?? avoided ?? 0),
    },
  };
}

export function normalizeWireCompression(raw: unknown, originalText: string): CompressionResult {
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  if (typeof r.compressed_text === "string" && typeof r.original_chars === "number") {
    return {
      original_chars: r.original_chars,
      compressed_chars: Number(r.compressed_chars ?? r.compressed_text.length),
      estimated_tokens_saved: Number(r.estimated_tokens_saved ?? 0),
      compressed_text: r.compressed_text,
    };
  }
  const metrics = (r.metrics && typeof r.metrics === "object" ? r.metrics : {}) as Record<
    string,
    unknown
  >;
  const msgs = Array.isArray(r.optimized_messages)
    ? (r.optimized_messages as Array<{ content?: unknown }>)
    : [];
  const compressedText = msgs
    .map((m) => (typeof m.content === "string" ? m.content : ""))
    .filter(Boolean)
    .join("\n");
  return {
    original_chars: originalText.length,
    compressed_chars: compressedText.length || Number(metrics.compressed_bytes ?? 0),
    estimated_tokens_saved: Number(metrics.tokens_saved ?? 0),
    compressed_text: compressedText,
  };
}

export function normalizeWireCasBlob(
  raw: unknown,
  content: string,
  fallbackHash: string,
): CasBlob {
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const fallbackBytes = new TextEncoder().encode(content).byteLength;
  return {
    hash: String(r.hash ?? fallbackHash),
    size_bytes: Number(r.size_bytes ?? r.bytes ?? fallbackBytes),
    content_preview:
      typeof r.content_preview === "string" ? r.content_preview : content.slice(0, 240),
    created_at:
      typeof r.created_at === "string" ? r.created_at : new Date().toISOString(),
  };
}

export function parseSseFrames(raw: string, initialIdOffset = 0): RunEvent[] {
  const blocks = raw.replace(/\r\n/g, "\n").split(/\n\n+/);
  const events: RunEvent[] = [];
  for (const block of blocks) {
    const trimmed = block.trim();
    if (!trimmed) continue;
    let id = initialIdOffset + events.length + 1;
    let event = "message";
    const dataLines: string[] = [];
    for (const line of trimmed.split("\n")) {
      if (line.startsWith(":")) continue;
      if (line.startsWith("id:")) {
        const parsedId = Number(line.slice(3).trim());
        if (Number.isFinite(parsedId)) id = parsedId;
      } else if (line.startsWith("event:")) {
        event = line.slice(6).trim();
      } else if (line.startsWith("data:")) {
        dataLines.push(line.slice(5).trim());
      }
    }
    if (dataLines.length === 0 && event === "message") continue;
    const dataStr = dataLines.length > 0 ? dataLines.join("\n") : "{}";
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

export async function readSseStream(
  res: Response,
  onFrame: (frame: RunEvent) => void,
  shouldStop?: () => boolean,
): Promise<void> {
  let nextSeq = 0;
  if (!res.body || typeof res.body.getReader !== "function") {
    const text = await res.text();
    for (const ev of parseSseFrames(text, nextSeq)) {
      nextSeq += 1;
      onFrame(ev);
      if (shouldStop?.()) break;
    }
    return;
  }
  const reader = res.body.getReader();
  const decoder = new TextDecoder();
  let buf = "";
  const emitCompleteBlocks = (flushAll: boolean) => {
    const normalized = buf.replace(/\r\n/g, "\n");
    const parts = normalized.split("\n\n");
    buf = flushAll ? "" : (parts.pop() ?? "");
    for (const part of parts) {
      if (!part.trim()) continue;
      const frames = parseSseFrames(part, nextSeq);
      nextSeq += frames.length;
      for (const frame of frames) {
        onFrame(frame);
        if (shouldStop?.()) return true;
      }
    }
    return false;
  };
  try {
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      buf += decoder.decode(value, { stream: true });
      if (emitCompleteBlocks(false)) {
        await reader.cancel().catch(() => undefined);
        return;
      }
    }
    buf += decoder.decode();
    emitCompleteBlocks(true);
  } finally {
    reader.releaseLock();
  }
}
