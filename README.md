<!-- [LAYER: CORE] -->

# HEAV3NS Federated Inference Fabric (`galxai`)

> **Federated Inference & Durable Execution Router** built on Cloudflare Edge primitives (Workers, Durable Objects, D1, Queues, R2) and aligned from the **GALXAI** shard/pool/federation architecture under **Joy-Zoning v10 + Domain-Driven Design (DDD)**.

---

## Executive Summary

The execution plane of an inference system is **not** complete when a request is dispatched to an external model provider—it is complete only when the user receives a **usable, attributable, cryptographically verifiable, and durably persisted result**.

`galxai` implements the **HEAV3NS Federated Inference Fabric**:
- **Tenant-Owned BYOK Shards**: Every provider API key (`OpenAI`, `Anthropic`, `Google`) is owned by a single tenant, encrypted with tenant-derived `AES-256-GCM` keys and Additional Authenticated Data (`AAD`), and gated by fresh capability evidence (`ModelEvidence`). Customer credentials are never pooled across tenants.
- **Workload-Specific Pools & Federated Routing**: Logical `WorkloadPool` coordinators (`PoolCoordinatorDO`) reference eligible tenant shards, enforce concurrency leases (`Lease`), track independent rate-limit cooldowns, and apply configurable routing policies (`LeastLoaded`, `ProviderPreference`, `RoundRobin`).
- **Durable Execution Runs (`ExecutionRun`)**: Every `POST /v1/runs` request creates a first-class 14-state execution lifecycle record in the `D1Ledger` backed by a **Transactional Outbox** (`OutboxDispatchEntry`) and atomic execution claims (`claim_execution`).
- **Dual Result Delivery (Live SSE + R2 Artifact Durability)**: Token deltas and tool calls are simultaneously published to live subscribers (`StreamHubDO`) and persisted as immutable sequenced segments in `R2ObjectStore` (`tenants/<tenant_id>/runs/<run_id>/events/<seq>.json`) alongside a SHA-256 verified `ResultManifest`.
- **Execution-Authority Safety (`RunStatus::Unknown`)**: Upstream timeouts or mid-flight worker crashes never trigger blind duplicate paid inference. Ambiguous in-flight runs transition to `UNKNOWN` until explicitly reconciled (`reconcile_unknown_run` / `recover_stalled_runs`).

---

## Documentation Suite

| Section | Path | Purpose |
| :--- | :--- | :--- |
| **Documentation Portal** | [`docs/README.md`](file:///Users/bozoegg/Desktop/GALXAI/docs/README.md) | Master index of all architectural, operational, and historical documentation |
| **Knowledgebase** | [`docs/knowledgebase/README.md`](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/README.md) | Deep technical reference covering the 3 planes, DDD domain model, security, HTTP API, and Joy-Zoning v10 |
| **Engineering Wiki** | [`docs/wiki/Home.md`](file:///Users/bozoegg/Desktop/GALXAI/docs/wiki/Home.md) | Developer onboarding, GALX-to-HEAV3NS concept mapping, federation guides, R2 layout, and FAQ |
| **Architecture Decision Records (ADRs)** | [`docs/adr/README.md`](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/README.md) | Formal architectural decisions (`ADR-0001` through `ADR-0006`) |
| **Post-Mortems** | [`docs/post-mortems/README.md`](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/README.md) | Blameless incident analyses and engineering mitigations (`PM-001` through `PM-005`) |
| **Operational Playbooks** | [`docs/playbooks/README.md`](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/README.md) | Actionable on-call runbooks for incident response, reconciliation, key rotation, and recovery (`PB-001` through `PB-005`) |

---

## Repository Structure & Joy-Zoning v10 Layers

```text
GALXAI/
├── Cargo.toml                  # Crate manifest & dependencies
├── spider.spec.json            # Joy-Zoning v10 + DDD structural resource map
├── stability.config.json       # Layer entropy, logic density & complexity thresholds
├── runner.md                   # Original architectural specification & design narrative
├── src/
│   ├── lib.rs                  # Library root & build_default_fabric constructor
│   ├── main.rs                 # End-to-end CLI demonstration binary
│   ├── domain/                 # [LAYER: DOMAIN] Pure DDD Aggregates, Value Objects, Specs & Events
│   │   ├── mod.rs
│   │   ├── errors.rs           # FabricError taxonomy
│   │   ├── identity.rs         # Validated TenantId, ShardId, PoolId, RunId value objects
│   │   ├── shard.rs            # Shard aggregate, ModelEvidence, Capability, ProviderKind
│   │   ├── pool.rs             # WorkloadPool aggregate, Lease, SelectionPolicy
│   │   ├── run.rs              # ExecutionRun aggregate, RunStatus 14-state machine, DTOs
│   │   └── specifications.rs   # DDD Specification<T> trait & FabricDomainEvent
│   ├── core/                   # [LAYER: CORE] Application Orchestration & JoyRide Execution Cache
│   │   ├── mod.rs
│   │   └── joyride/            # Bounded hot-execution cache, SHA-256 keys & output summaries
│   ├── plumbing/               # [LAYER: PLUMBING] Stateless Crypto, Poison-Resilient Sync & Linter
│   │   ├── mod.rs
│   │   ├── crypto.rs           # AesGcmVault, EncryptedEnvelope, constant_time_eq, sha256_hex
│   │   ├── sync.rs             # SharedState<T> poison-resilient RwLock wrapper
│   │   └── joy_zoning.rs       # Joy-Zoning v10 architectural linter & layer classifier
│   ├── crypto.rs               # CredentialVault facade
│   ├── federation.rs           # ShardRegistry, PoolCoordinatorDO, FederationRouter
│   ├── execution.rs            # HeavensFabric engine, StreamHubDO, DispatchQueue
│   ├── ledger.rs               # D1Ledger system of record & transactional outbox
│   ├── storage.rs              # R2ObjectStore immutable segments & SHA-256 ResultManifest
│   ├── providers.rs            # ProviderAdapterRegistry & fault injection harness
│   └── api.rs                  # [LAYER: UI] Axum HTTP Gateway & SSE endpoints
├── tests/
│   └── acceptance.rs           # 17 end-to-end acceptance & fault-injection scenarios
└── docs/
    ├── README.md
    ├── knowledgebase/          # KB-01 through KB-05
    ├── wiki/                   # Home, Getting Started, Federation, R2 Layout, FAQ
    ├── adr/                    # ADR-0001 through ADR-0006
    ├── post-mortems/           # PM-001 through PM-005
    └── playbooks/              # PB-001 through PB-005
```

---

## Quickstart

### 1. Run the Demo Binary

```bash
cargo run
```

This initializes a `HeavensFabric` instance, registers `tenant_A` with encrypted OpenAI (`gpt-4o`) and Anthropic (`claude-3-7-sonnet`) shards, configures workload pools (`pool_reasoning`, `pool_fast`), submits an idempotent run, executes it via the runner worker, replays persisted SSE events from R2, and verifies the `ResultManifest` SHA-256 checksum.

### 2. Run the Full Acceptance & Documentation Test Suite

```bash
cargo test
```

All acceptance criteria from `runner.md` (single/multi-key routing, multi-provider pools, expired capability rejection, 429 rate-limit cooldowns, idempotency, concurrency leases, SSE disconnect/reconnect replay, timeout `UNKNOWN` protection, tenant isolation, R2 manifest verification, and HTTP gateway endpoints) are verified in [`tests/acceptance.rs`](file:///Users/bozoegg/Desktop/GALXAI/tests/acceptance.rs).

