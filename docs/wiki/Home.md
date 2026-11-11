<!-- [LAYER: UI] -->

# HEAV3NS Engineering Wiki — Home

Welcome to the **GALXAI / HEAV3NS Rust workspace engineering wiki**.

> **Current-state note:** The repository contains an in-process Axum demonstration and offline research harnesses. `D1Ledger`, `R2ObjectStore`, `DispatchQueue`, and `StreamHubDO` are local abstractions backed by process memory; provider responses are simulated. The Cloudflare fabric described here is a target mapping, not a deployed integration.

---

## Wiki Navigation

1. [**Home & Current Implementation Map**](Home.md) *(current page)*
2. [**Getting Started & Developer Guide**](Getting-Started-and-Developer-Guide.md)
3. [**Federation, Shards & Workload Pools**](Federation-Shards-and-Pools.md)
4. [**Execution Recovery Model & Artifact Layout**](Durable-Execution-and-R2-Storage-Layout.md)
5. [**Workload-Aware Execution Strategy**](Workload-Aware-Execution-Strategy.md)
6. [**FAQ & Troubleshooting**](FAQ-and-Troubleshooting.md)

**Related Documentation Sections**:
- [Knowledgebase (`docs/knowledgebase/`)](../knowledgebase/README.md)
- [Architecture Decision Records (`docs/adr/`)](../adr/README.md)
- [Incident Post-Mortems (`docs/post-mortems/`)](../post-mortems/README.md)
- [Operational Playbooks (`docs/playbooks/`)](../playbooks/README.md)

---

## Domain Concepts and Intended Cloud Mapping

The Rust model preserves GALXAI's tenant-owned shards, workload pools, capability evidence, leases, cooldowns, and run receipts. Their Cloudflare equivalents below describe intended adapter boundaries only. See the [system architecture reference](../knowledgebase/01-system-architecture.md) for what is actually executable today.

| GALXAI concept | Intended external mapping | Current local implementation |
| :--- | :--- | :--- |
| **Shard** | Tenant credential and provider capability record | [`domain::Shard`](../../src/domain/shard.rs#L76-L88), local [`ShardRegistry`](../../src/federation.rs#L15-L18) |
| **Pool** | Tenant-scoped routing group | [`domain::WorkloadPool`](../../src/domain/pool.rs#L28-L37), stored in the in-memory ledger model |
| **Federation** | Capability-aware coordination across pools | [`FederationRouter`](../../src/federation.rs#L342-L345) in one process |
| **Capability evidence** | Provider/model capability record with freshness window | [`ModelEvidence`](../../src/domain/shard.rs#L43-L48), [`Shard::supports`](../../src/domain/shard.rs#L90-L100) |
| **Shard selection** | Durable-object coordination or equivalent | [`PoolCoordinatorDO::acquire_lease`](../../src/federation.rs#L136-L255), implemented with local state |
| **Cooldown** | Persisted per-shard and per-pool rate-limit/backoff state | [`ShardAvailability::Cooldown`](../../src/domain/shard.rs#L63), local failure handling |
| **Lease** | Shared concurrency reservation | [`domain::Lease`](../../src/domain/pool.rs#L11-L18), held in process memory |
| **Relay** | Queue worker and live provider protocol adapter | [`HeavensFabric`](../../src/execution.rs#L105-L113) and generated-response [`ProviderAdapterRegistry`](../../src/providers.rs#L43-L45) |
| **Receipt** | Durable run record and object-store manifest | [`ExecutionRun`](../../src/domain/run.rs#L102-L119), locally stored [`ResultManifest`](../../src/domain/run.rs#L216-L229) |

---

## Core Design Principles

1. **Executable Today**: Tenant isolation rules, capability matching, leases, run transitions, local event/result handling, fault injection, JoyRide/single-flight models, and commission study engines run in process.
2. **Not Provided Yet**: Cloudflare Workers/Durable Objects/D1/Queues/R2 adapters, process-independent persistence, live provider HTTP calls, production secret management, deployment configuration, and account-level telemetry.
3. **Research Strategy**: Workload-aware direct bypass is a study policy. The evidence supports a selective pilot hypothesis for safe repetitive traffic, while Direct remains a valid and often better result. See [Workload-Aware Execution Strategy](Workload-Aware-Execution-Strategy.md).
4. **Failure Semantics in the Model**: Injected ambiguous provider failures transition to `UNKNOWN`; this tests state handling, not real provider billing or live incident recovery.

