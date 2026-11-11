<!-- [LAYER: UI] -->

# HEAV3NS Federated Inference Fabric (`galxai`)

[![Joyzoned](https://img.shields.io/badge/architecture-Joyzoned-blueviolet)](https://github.com/CardSorting/HEAV3NS-JOY)

> **Federated Inference & Durable Execution Router** built on Cloudflare Edge primitives (Workers, Durable Objects, D1, Queues, R2) and aligned from the **GALXAI** shard/pool/federation architecture under strict **Joy-Zoning v10 + Domain-Driven Design (DDD)** governance.

---

## Joyzoning Architectural Sovereignty

This repository follows the five-zone Joyzoning model and the repository-specific controls in:

- [AGENTS.md](AGENTS.md): required agent workflow, zone rules, and self-check.
- [SOUL.md](SOUL.md): operating principles for coding agents.
- [CONTRIBUTING.md](CONTRIBUTING.md): contributor, documentation, and verification requirements.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) and [SUPPORT.md](SUPPORT.md): community conduct and support routes.
- [SECURITY.md](SECURITY.md): private vulnerability reporting and scope.
- [CHANGELOG.md](CHANGELOG.md) and [ROADMAP.md](ROADMAP.md): project history and planned work.
- [VALIDATION_REPORT.md](VALIDATION_REPORT.md): dated results from the latest local verification run.
- [Constitution](docs/CONSTITUTION.md) and [Project Map](docs/PROJECT_MAP.md): architecture invariants and current path ownership.
- [Specifications](spec/00-CANONICAL-MODEL.md) and [Workflows](workflows/01-TRIAD-AUDIT-PLANNING.md): normative rules and engineering methods.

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
| **Documentation Portal** | [`docs/README.md`](docs/README.md) | Master index of all architectural, operational, and historical documentation |
| **Knowledgebase** | [`docs/knowledgebase/README.md`](docs/knowledgebase/README.md) | Deep technical reference covering the 3 planes, DDD domain model, security, HTTP API, and Joy-Zoning v10 |
| **Engineering Wiki** | [`docs/wiki/Home.md`](docs/wiki/Home.md) | Developer onboarding, GALX-to-HEAV3NS concept mapping, federation guides, R2 layout, and FAQ |
| **Architecture Decision Records (ADRs)** | [`docs/adr/README.md`](docs/adr/README.md) | Formal architectural decisions (`ADR-0001` through `ADR-0006`) |
| **Post-Mortems** | [`docs/post-mortems/README.md`](docs/post-mortems/README.md) | Blameless incident analyses and engineering mitigations (`PM-001` through `PM-005`) |
| **Operational Playbooks** | [`docs/playbooks/README.md`](docs/playbooks/README.md) | Actionable on-call runbooks for incident response, reconciliation, key rotation, and recovery (`PB-001` through `PB-005`) |
| **Contributor Guide** | [`CONTRIBUTING.md`](CONTRIBUTING.md) | Required change, review, documentation, and verification process |
| **Documentation Guide** | [`docs/DOCS_GUIDE.md`](docs/DOCS_GUIDE.md) | Taxonomy, style, evidence, links, and templates |
| **Code-to-Doc Map** | [`docs/CODE_TO_DOC_MAP.md`](docs/CODE_TO_DOC_MAP.md) | Documentation updates required by code area |
| **Operations** | [`docs/OPERATIONS.md`](docs/OPERATIONS.md) | Operational checks and incident routing |
| **Security Policy** | [`SECURITY.md`](SECURITY.md) | Private vulnerability reporting and scope |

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
├── VALIDATION_REPORT.md        # Dated local verification snapshot
├── CONTRIBUTING.md             # Contribution and review procedure
├── SECURITY.md                 # Private vulnerability reporting
├── runner.md                   # [LAYER: UI] Original architectural specification
├── bin/                        # [LAYER: UI] joy-check and joy CLI tools
├── spec/                       # [LAYER: DOMAIN] 00..05 Joyzoning specifications
├── workflows/                  # [LAYER: CORE] 01..05 Standard operating procedures
├── src/
│   ├── domain/                 # [LAYER: DOMAIN] Domain model, interfaces, simulations, policies
│   ├── core/                   # [LAYER: CORE] Execution, JoyRide, capacity and simulation orchestration
│   ├── plumbing/               # [LAYER: PLUMBING] Stateless primitives and architectural validator
│   ├── ui/                     # [LAYER: UI] CLI and user-facing presentation
│   ├── execution.rs            # [LAYER: CORE] Durable execution lifecycle
│   ├── federation.rs           # [LAYER: CORE] Shard, pool, and federation routing
│   ├── api.rs                  # [LAYER: UI] HTTP gateway and SSE delivery
│   └── crypto.rs, ledger.rs, providers.rs, storage.rs # [LAYER: INFRASTRUCTURE]
├── tests/                      # [LAYER: UI] Acceptance and integration coverage
├── docs/                       # Reference, operations, decisions, incidents, and research
└── deliverables/               # Reviewed report and presentation artifacts
```

---

## Quickstart & Verification

### Run all repository checks

```bash
npm run verify
```

This runs formatting, Rust tests, Clippy, the strict Joyzoning audit, documentation integrity, and the portable Trinity self-test.

### Run a focused check

```bash
node bin/joy-check.mjs . --theme strict
npm run docs:check
cargo test
```

### Inspect architecture health

```bash
node bin/joy-check.mjs . --doctor
```

See [Getting Started](docs/GETTING_STARTED.md) for the local workflow and [CI Integration](docs/CI_INTEGRATION.md) for the pull request gate.

The acceptance coverage is in [`tests/acceptance.rs`](tests/acceptance.rs); each test documents the behavior it exercises. See [Validation Report](VALIDATION_REPORT.md) for the latest dated check evidence.

