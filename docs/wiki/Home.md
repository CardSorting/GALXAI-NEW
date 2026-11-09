<!-- [LAYER: CORE] -->

# HEAV3NS Engineering Wiki — Home

Welcome to the **HEAV3NS Federated Inference Fabric (`galxai`) Engineering Wiki**.

---

## Wiki Navigation

1. [**Home & GALX-to-HEAV3NS Translation Matrix**](file:///Users/bozoegg/Desktop/GALXAI/docs/wiki/Home.md) *(current page)*
2. [**Getting Started & Developer Guide**](file:///Users/bozoegg/Desktop/GALXAI/docs/wiki/Getting-Started-and-Developer-Guide.md)
3. [**Federation, Shards & Workload Pools**](file:///Users/bozoegg/Desktop/GALXAI/docs/wiki/Federation-Shards-and-Pools.md)
4. [**Durable Execution & R2 Storage Layout**](file:///Users/bozoegg/Desktop/GALXAI/docs/wiki/Durable-Execution-and-R2-Storage-Layout.md)
5. [**FAQ & Troubleshooting**](file:///Users/bozoegg/Desktop/GALXAI/docs/wiki/FAQ-and-Troubleshooting.md)

**Related Documentation Sections**:
- [Knowledgebase (`docs/knowledgebase/`)](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/README.md)
- [Architecture Decision Records (`docs/adr/`)](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/README.md)
- [Incident Post-Mortems (`docs/post-mortems/`)](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/README.md)
- [Operational Playbooks (`docs/playbooks/`)](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/README.md)

---

## How GALXAI Translates to the HEAV3NS Cloud Fabric

The central architectural insight of `galxai` is that **GALXAI's federation primitives (Shards, Pools, Capability Registries, Leases, Cooldowns, and Receipts) map naturally onto Cloudflare's edge coordination substrate**—with one crucial ownership boundary change: **every shard belongs to a single tenant (BYOK)**.

| GALXAI Concept | HEAV3NS Cloud Fabric Equivalent | Concrete Rust Implementation |
| :--- | :--- | :--- |
| **Shard** | Customer-owned provider credential (`OpenAI`, `Anthropic`, `Google`) and its verified capabilities | [`domain::Shard`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L76-L88), [`federation::ShardRegistry`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L15-L18) |
| **Pool** | Collection of eligible tenant shards serving a compatible workload | [`domain::WorkloadPool`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/pool.rs#L28-L37) |
| **Federation** | Coordination and capability-aware routing across independent workload pools | [`federation::FederationRouter`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L342-L345) |
| **Capability Registry** | Freshness-verified provider/model capability index (`verified_at`, `expires_at`) | [`domain::ModelEvidence`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L43-L48), [`Shard::supports`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L90-L100) |
| **Shard Selection** | Capability-aware credential selection (`LeastLoaded`, `ProviderPreference`, `RoundRobin`) | [`federation::PoolCoordinatorDO::acquire_lease`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L136-L255) |
| **Cooldown** | Per-shard and per-pool rate-limit (HTTP 429) and failure backoff state | [`ShardAvailability::Cooldown`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L63), [`report_shard_rate_limit`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L274-L306) |
| **Lease** | Exclusive concurrency reservation on a shard within a pool | [`domain::Lease`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/pool.rs#L11-L18) |
| **Relay** | Inference execution runner & multi-provider protocol adapter | [`execution::HeavensFabric`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs#L105-L113), [`providers::ProviderAdapterRegistry`](file:///Users/bozoegg/Desktop/GALXAI/src/providers.rs#L43-L45) |
| **Receipt** | Durable execution record, usage attribution, and SHA-256 R2 manifest | [`domain::ExecutionRun`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L102-L119), [`domain::ResultManifest`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L216-L229), [`domain::AttributionRecord`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L88-L98) |

---

## Core Design Principles

1. **Scope Discipline (What V1 Is and Is Not)**:
   - **Included in V1**: Multi-provider BYOK shards, AES-256-GCM tenant-bound encryption, capability discovery & freshness checks, multi-pool participation, federated routing, concurrent admission leases, live SSE streaming, R2 durable event segments & manifests, reconnect replay via `Last-Event-ID`, and usage attribution.
   - **Explicitly Excluded in V1**: Local OptiPlex hardware inference, Kubernetes worker fleets, customer-hosted execution agents, autonomous server-side tool execution (tool calls are returned as structured output chunks), and wholesale inference reselling.
2. **Client-Independent Durability**:
   - The execution run survives browser refreshes, mobile network drops, and client disconnects.
3. **Execution Authority over Blind Retries**:
   - An ambiguous upstream timeout transitions the run to `UNKNOWN` rather than re-submitting a duplicate billable inference request.

