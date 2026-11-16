<!-- [LAYER: UI] -->
# KB-01: System Architecture and Current Implementation Boundary

## Scope

GALXAI is a Rust 2021 repository with two related but distinct executable surfaces: an in-process inference-fabric demonstration and offline deterministic/synthetic research harnesses. The code models Cloudflare D1, R2, Queues, Durable Objects, and provider behavior behind Rust types, but the workspace contains no deployed Cloudflare adapters, distributed persistence, or live provider HTTP client. A type named `D1Ledger` or `R2ObjectStore` describes an interface/model role; it does not mean the workspace is connected to that service.

The tested system is therefore a local correctness and study model. It can exercise tenant checks, run transitions, queue behavior, event storage/replay, content-addressable storage, JoyRide, single-flight, and capacity scheduling in process memory. These tests do not establish survival across process loss, distributed consistency, live provider behavior, production security certification, or a production service-level objective.

## Repository architecture

The code follows the five-zone map in [`stability.config.json`](../../stability.config.json) and [`spider.spec.json`](../../spider.spec.json):

```mermaid
flowchart LR
  UI["UI: Axum routes, CLI, reports"] --> CORE["CORE: execution, routing, JoyRide, studies"]
  CORE --> DOMAIN["DOMAIN: contracts, lifecycle, policies, records"]
  INFRA["INFRASTRUCTURE: in-process ledger, store, queue and provider adapters"] --> DOMAIN
  CORE --> PLUMBING["PLUMBING: crypto and poison-resilient state"]
  INFRA --> PLUMBING
```

| Concern | Current implementation | Persistence or service boundary |
|---|---|---|
| HTTP interface | Axum router in [`src/api.rs`](../../src/api.rs) | Local Rust process; not deployed as a Cloudflare Worker |
| Tenant, shard, pool, and run ledger | [`D1Ledger`](../../src/ledger.rs), implementing the ledger interface with `SharedState<HashMap/Vec>` | Process memory; restart durability is not provided |
| Run queue and live event hub | [`DispatchQueue`, `StreamHubDO`, and `CmsChatSignal`](../../src/core/stream_queue.rs) (re-exported via [`src/execution.rs`](../../src/execution.rs)) | In-process `VecDeque` and bounded Tokio broadcast/MPSC channels (`4096`) + optional Redis/Cloudflare Queues |
| Artifact/event/CAS storage | [`R2ObjectStore`](../../src/storage.rs) & [`cas_store.rs`](../../src/infrastructure/cas_store.rs) | Lock-free disk/R2 writes with `O(N)` single-pass CAS garbage collection and numeric sequence replay sorting |
| Provider execution | [`ProviderAdapterRegistry`](../../src/providers.rs) | Generates deterministic local responses and supports injected faults; validates SSRF/IPv6/CGNAT rules before external HTTP |
| Inference orchestration | [`HeavensFabric`](../../src/execution.rs), [`sync_runner.rs`](../../src/core/sync_runner.rs), [`async_runner.rs`](../../src/core/async_runner.rs), [`reconciliation.rs`](../../src/core/reconciliation.rs), [`FederationRouter`](../../src/federation.rs) | Cross-pool atomic shard leases, Cloudflare D1 hydration -> `recover_on_startup`, and graceful shutdown drain (`single_flight.shutdown()` + `ledger.compact()`) |
| Reuse and candidate studies | [`src/core/joyride/`](../../src/core/joyride/mod.rs), [`src/core/simulation/`](../../src/core/simulation/mod.rs) | Local cache and seeded synthetic/discrete-event models |

## In-process execution path

The demo in [`src/main.rs`](../../src/main.rs) builds the default fabric, registers sample tenant/shard/pool records, submits a request, processes a local queue item, and reads the stored result/events. The Axum endpoints exercise the same in-process abstractions. A simplified path is:

```mermaid
sequenceDiagram
  actor Client
  participant API as Axum API
  participant Core as HeavensFabric / FederationRouter
  participant Ledger as In-memory D1Ledger model
  participant Queue as In-memory DispatchQueue
  participant Store as In-memory R2ObjectStore model
  participant Provider as Simulated ProviderAdapterRegistry
  Client->>API: submit request
  API->>Ledger: authenticate and create run
  API->>Core: select shard and reserve lease
  Core->>Ledger: commit run/outbox state under local lock
  Core->>Queue: enqueue run reference
  Queue->>Core: process run
  Core->>Provider: execute local simulated response
  Core->>Store: write event segments/result/manifest to process memory
  API-->>Client: status, events, or result
```

The implementation tests idempotency, lease admission, state transitions, fault handling, attribution, event replay, and integrity within one process. Because all stores are volatile, references to “durable” in the model describe the contract being exercised; they do not describe durable persistence in the current executable.

## Research and strategy path

The study engine compares Direct, JoyRide, single-flight, their pair, Full GALX, and workload-aware bypass candidates. Commission 12's request-mix selector and Commission 13's workload-family bypass are separate offline policies; neither controls live API traffic. See [KB-06: Execution Strategies](06-execution-strategies-and-candidate-study.md), [ADR-0007](../adr/ADR-0007-selective-execution-with-direct-bypass.md), and the [Commission 15C evidence review](../COMMISSION-15C-DECK-FINDINGS-REVIEW.md).

In Commission 13's matched synthetic provider-limited case, Direct completed 7 of 40 cold-unique competitors and 15 of 80 requests overall. Selective and Full each completed 39 competitors and 79 total; Selective's modeled GALX charge was half Full's. The case failed the latency, failure/deadline, and utilization gates. This demonstrates conditional capacity reassignment inside the model, not production throughput.

## Architectural boundary for future adapters

Domain interfaces define the intended contracts for persistent ledger, object storage, credential vault, and provider adapters. A production implementation would need concrete external adapters, secrets and deployment configuration, durable cross-process queueing, provider telemetry, distributed concurrency tests, and reconciliation against real bills and capacity limits. None is implied by the current in-memory adapters or by passing local acceptance tests.

For actual paths and ownership, see the [Project Map](../PROJECT_MAP.md). For the state model, see [KB-02](02-domain-model-and-state-machine.md); for reuse and JoyRide details, see [KB-05](05-joyride-cache-and-joy-zoning.md).
