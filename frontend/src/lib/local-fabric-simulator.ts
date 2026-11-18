// [LAYER: UI]
import {
  allocateUniqueSubdomain,
  buildAppDomain,
  buildAppUrl,
  normalizeCustomDomain,
  slugifyDomainLabel,
  validateCustomDomain,
} from "./domain-utils.ts";
import { sha256Hex } from "./utils.ts";
import type {
  CacheStatsResponse,
  CasBlob,
  CmsAppRecord,
  RunSubmissionRequest,
  ShardRecord,
  UsageAttribution,
  WorkloadPool,
} from "@/types/galxai";

const tenantSimulators = new Map<string, LocalFabricSimulator>();

export function getSimulatorForTenant(tenantId: string): LocalFabricSimulator {
  const key = tenantId.trim() || "tenant_A";
  let sim = tenantSimulators.get(key);
  if (!sim) {
    sim = new LocalFabricSimulator(key);
    tenantSimulators.set(key, sim);
  }
  return sim;
}

export class LocalFabricSimulator {
  readonly tenantId: string;
  shards: ShardRecord[];
  pools: WorkloadPool[];

  constructor(tenantId = "tenant_A") {
    this.tenantId = tenantId.trim() || "tenant_A";
    this.shards = [
      {
        shard_id: "shard_a1_openai",
        tenant_id: this.tenantId,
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
        tenant_id: this.tenantId,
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
        tenant_id: this.tenantId,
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
    this.pools = [
      {
        pool_id: "pool_reasoning",
        tenant_id: this.tenantId,
        name: "Reasoning Pool",
        required_capabilities: ["Reasoning"],
        supported_models: ["gpt-4o", "claude-3-7-sonnet", "gemini-2.5-pro", "o3-mini"],
        shard_ids: ["shard_a1_openai", "shard_a2_anthropic", "shard_a3_gemini"],
        policy: "LeastLoaded",
        max_pool_concurrency: 10,
      },
      {
        pool_id: "pool_fast",
        tenant_id: this.tenantId,
        name: "Fast Inference Pool",
        required_capabilities: ["LowLatency"],
        supported_models: ["gpt-4o", "gemini-2.5-pro"],
        shard_ids: ["shard_a1_openai", "shard_a3_gemini"],
        policy: "LeastLoaded",
        max_pool_concurrency: 8,
      },
    ];
  }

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
  cmsApps: Map<string, CmsAppRecord> = new Map();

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
- **Tenant Isolation**: Authored and scoped to \`${this.tenantId}\` with encrypted credential lookup.
- **Durable Execution**: Event stream persisted to R2 segments with SHA-256 manifest verification.
- **Efficiency**: JoyRide cache checked prior to dispatch; token usage attributed to \`${shard.shard_id}\`.

You can inspect the raw **SSE Events**, **R2 Manifest**, and **Federation Trace** in the inspector panel on the right.`;
  }

  /** Simulates multi-tenant `HEAV3NS-PRESS` publishing with domain & custom-domain conflict checks. */
  async simulatePublishCmsApp(
    tenantId: string,
    appId: string,
    req: { slug: string; visibility: "public" | "workspace" | "private"; custom_domain?: string },
  ): Promise<CmsAppRecord> {
    const key = `${tenantId}:${appId}`;
    const existing = this.cmsApps.get(key);
    if (!existing) throw new Error(`CMS app '${appId}' not found`);

    const allPublishedApps = Array.from(tenantSimulators.values())
      .flatMap((s) => Array.from(s.cmsApps.values()))
      .concat(Array.from(this.cmsApps.values()));

    const takenSlugs = allPublishedApps
      .filter((a) => a.app_id !== appId && a.published?.is_published)
      .map((a) => a.published!.slug.toLowerCase());

    const requested = req.slug.trim().toLowerCase();
    let finalSlug: string;
    if (!requested) {
      finalSlug = allocateUniqueSubdomain(existing.name, appId, takenSlugs);
    } else {
      finalSlug = slugifyDomainLabel(requested, appId);
      if (takenSlugs.includes(finalSlug)) {
        throw new Error(`CMS slug '${finalSlug}' is already claimed by another deployment`);
      }
    }

    const normalizedCustomDomain = normalizeCustomDomain(req.custom_domain);
    if (normalizedCustomDomain) {
      const domainError = validateCustomDomain(normalizedCustomDomain);
      if (domainError) throw new Error(domainError);
      const domainTaken = allPublishedApps.some(
        (a) =>
          a.app_id !== appId &&
          a.published?.is_published &&
          a.published.custom_domain?.toLowerCase() === normalizedCustomDomain,
      );
      if (domainTaken) {
        throw new Error(
          `custom_domain '${normalizedCustomDomain}' is already claimed by another deployment`,
        );
      }
    }

    const casHash = await sha256Hex(JSON.stringify(existing.files));
    const next: CmsAppRecord = {
      ...existing,
      published: {
        is_published: true,
        publish_target: "heav3ns-press",
        micro_engine: "HEAV3NS-MICRO",
        micro_revision: existing.micro_revision,
        slug: finalSlug,
        domain: buildAppDomain(finalSlug),
        published_url: buildAppUrl(finalSlug, normalizedCustomDomain),
        visibility: req.visibility,
        custom_domain: normalizedCustomDomain ?? null,
        bundle_cas_hash: casHash,
        published_at: new Date().toISOString(),
      },
      updated_at: new Date().toISOString(),
    };
    this.cmsApps.set(key, next);
    return next;
  }
}
