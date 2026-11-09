<!-- [LAYER: CORE] -->

# HEAV3NS Federated Inference Fabric (`galxai`)

[![Joyzoned](https://img.shields.io/badge/architecture-Joyzoned-blueviolet)](https://github.com/CardSorting/HEAV3NS-JOY)

> **Federated Inference & Durable Execution Router** built on Cloudflare Edge primitives (Workers, Durable Objects, D1, Queues, R2) and aligned from the **GALXAI** shard/pool/federation architecture under strict **Joy-Zoning v10 + Domain-Driven Design (DDD)** governance.

---

## Joyzoning Architectural Sovereignty

This repository strictly conforms to the conventions, strategies, and operational protocols of **HEAV3NS-JOY**:
- **[AGENTS.md](AGENTS.md)**: Operational Acquisition Protocol for Coding Agents (the 5 phases, mandatory rules, and 8-point self-check rubric).
- **[SOUL.md](SOUL.md)**: Operating principles for coding agents (Sovereignty first, Proof before mutation, Smallest sufficient context).
- **[VALIDATION_REPORT.md](VALIDATION_REPORT.md)**: Comprehensive sovereign audit report proving **100% Joyzoning Conformance (0 blocking violations)** and **100% Stability Index**.
- **[docs/CONSTITUTION.md](docs/CONSTITUTION.md)**: The Sovereign Constitution of the HEAV3NS Fabric.
- **[docs/PROJECT_MAP.md](docs/PROJECT_MAP.md)**: 1-to-1 directory map of all zones, files, line counts, and contracts.
- **[spec/](spec/00-CANONICAL-MODEL.md)**: Formal Joyzoning specifications (`00-CANONICAL-MODEL` through `05-PORTABLE-SUBSTRATE-TRINITY`).
- **[workflows/](workflows/01-TRIAD-AUDIT-PLANNING.md)**: Standard operating procedures (Triad Audit, Tactical Refactoring SOPs, JoyRide ergonomics).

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
├── package.json                # Verification scripts & Joyzoning tools
├── spider.spec.json            # Joy-Zoning v10 + DDD structural resource map
├── stability.config.json       # Layer entropy, logic density & complexity thresholds
├── SOUL.md                     # Agent soul & operating principles
├── AGENTS.md                   # Operational acquisition protocol for agents
├── VALIDATION_REPORT.md        # 100% Joyzoning sovereign conformance audit report
├── runner.md                   # [LAYER: UI] Original architectural specification
├── bin/                        # [LAYER: UI] joy-check and joy CLI tools
├── spec/                       # [LAYER: DOMAIN] 00..05 Joyzoning specifications
├── workflows/                  # [LAYER: CORE] 01..05 Standard operating procedures
├── src/
│   ├── lib.rs                  # [LAYER: CORE] Composition root & build_default_fabric
│   ├── main.rs                 # [LAYER: UI] End-to-end CLI demonstration binary
│   ├── domain/                 # [LAYER: DOMAIN] Pure DDD Aggregates, Interfaces & Specs
│   │   ├── mod.rs
│   │   ├── interfaces/         # Formal Contractual Sovereignty traits (ID1Ledger, etc.)
│   │   ├── types/              # Pure domain value types & DTOs
│   │   ├── errors.rs           # FabricError taxonomy
│   │   ├── identity.rs         # Validated TenantId, ShardId, PoolId, RunId
│   │   ├── shard.rs            # Shard aggregate, ModelEvidence, Capability, ProviderKind
│   │   ├── pool.rs             # WorkloadPool aggregate, Lease, SelectionPolicy
│   │   ├── run.rs              # ExecutionRun aggregate, RunStatus 14-state machine
│   │   └── specifications.rs   # DDD Specification<T> trait & FabricDomainEvent
│   ├── core/                   # [LAYER: CORE] Application Orchestration & JoyRide Cache
│   │   ├── mod.rs
│   │   └── joyride/            # Bounded hot-execution cache & SHA-256 keys
│   ├── plumbing/               # [LAYER: PLUMBING] Stateless Crypto, Sync & Linter
│   │   ├── mod.rs
│   │   ├── crypto.rs           # AesGcmVault, constant_time_eq, sha256_hex
│   │   ├── sync.rs             # SharedState<T> poison-resilient RwLock wrapper
│   │   └── joy_zoning.rs       # Joy-Zoning v10 architectural linter
│   ├── crypto.rs               # [LAYER: INFRASTRUCTURE] CredentialVault (implements ICredentialVault)
│   ├── federation.rs           # [LAYER: CORE] ShardRegistry, PoolCoordinatorDO, Router
│   ├── execution.rs            # [LAYER: CORE] HeavensFabric engine, StreamHubDO, DispatchQueue
│   ├── ledger.rs               # [LAYER: INFRASTRUCTURE] D1Ledger (implements ID1Ledger)
│   ├── storage.rs              # [LAYER: INFRASTRUCTURE] R2ObjectStore (implements IR2ObjectStore)
│   ├── providers.rs            # [LAYER: INFRASTRUCTURE] ProviderAdapterRegistry (implements IProviderAdapterRegistry)
│   └── api.rs                  # [LAYER: UI] Axum HTTP Gateway & SSE endpoints
├── tests/
│   └── acceptance.rs           # [LAYER: UI] 18 end-to-end acceptance & fault-injection scenarios
└── docs/
    ├── README.md               # Master documentation index
    ├── CONSTITUTION.md         # Sovereign Constitution
    ├── PROJECT_MAP.md          # 1-to-1 directory and zone map
    ├── knowledgebase/          # KB-01 through KB-05
    ├── wiki/                   # Home, Getting Started, Federation, R2 Layout, FAQ
    ├── adr/                    # ADR-0001 through ADR-0006
    ├── post-mortems/           # PM-001 through PM-005
    └── playbooks/              # PB-001 through PB-005
```

---

## Quickstart & Verification

### 1. Run the Full Rust Test Suite

```bash
cargo test
```

All 18 acceptance scenarios (BYOK shards, lease reservations, 429 rate-limit cooldowns, upstream timeouts and `UNKNOWN` reconciliation, R2 immutable segment persistence, SSE event replays, and documentation integrity) are verified.

### 2. Run the Sovereign Joyzoning Audit

```bash
node bin/joy-check.mjs .
```

Verifies 100% Joyzoning conformance across all 5 canonical zones, strict DAG acyclicity, zero cross-zone axiomatic leaks, and top-of-file `[LAYER]` tags.

### 3. Run the Architectural Health Doctor

```bash
node bin/joy-check.mjs . --doctor
```

Renders multivariate structural metrics, Gini hubbiness, logic density hotspots, Tarjan bridges, and contract coverage.
```

All acceptance criteria from `runner.md` (single/multi-key routing, multi-provider pools, expired capability rejection, 429 rate-limit cooldowns, idempotency, concurrency leases, SSE disconnect/reconnect replay, timeout `UNKNOWN` protection, tenant isolation, R2 manifest verification, and HTTP gateway endpoints) are verified in [`tests/acceptance.rs`](file:///Users/bozoegg/Desktop/GALXAI/tests/acceptance.rs).

