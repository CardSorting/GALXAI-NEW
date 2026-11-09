<!-- [LAYER: CORE] -->

# HEAV3NS Federated Inference Fabric — Documentation Portal

Welcome to the central documentation hub for the **HEAV3NS Federated Inference Fabric (`galxai`)**. This portal indexes the **Knowledgebase**, **Engineering Wiki**, **Architecture Decision Records (ADRs)**, **Post-Mortems**, and **Operational Playbooks**.

---

## 1. Knowledgebase (`docs/knowledgebase/`)

Authoritative architectural and reference documentation for the codebase:

- [**Knowledgebase Index**](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/README.md)
- [**KB-01: System Architecture & Three-Plane Design**](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/01-system-architecture.md) — Control Plane, Execution Plane, Durability & Delivery Plane, Cloudflare component mapping, and end-to-end request lifecycle.
- [**KB-02: Domain Model, Aggregates & State Machine**](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/02-domain-model-and-state-machine.md) — `Shard`, `WorkloadPool`, `Lease`, `ExecutionRun`, the 14-state `RunStatus` machine, DDD `Specification<T>` rules, and `FabricDomainEvent`.
- [**KB-03: Security, Cryptography & Tenant Isolation**](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/03-security-and-tenant-isolation.md) — Tenant-bound `AES-256-GCM` encryption with AAD, unique nonce generation, secret redaction, constant-time token verification, and zero cross-tenant sharing invariants.
- [**KB-04: HTTP API Reference & Delivery Modes**](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/04-api-reference-and-delivery-modes.md) — Complete specification of `/v1/shards`, `/v1/pools`, `/v1/runs`, SSE `/events` replay with `Last-Event-ID`, `/result`, `/manifest`, `/usage`, and error codes.
- [**KB-05: JoyRide Execution Cache & Joy-Zoning v10 Governance**](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/05-joyride-cache-and-joy-zoning.md) — JoyRide hot-path caching, canonical SHA-256 fingerprinting, memory budgets, `SharedState<T>` poison-resilient synchronization, and Joy-Zoning v10 layer enforcement.

---

## 2. Engineering Wiki (`docs/wiki/`)

Developer guides, conceptual translations from GALXAI, and troubleshooting:

- [**Wiki Home**](file:///Users/bozoegg/Desktop/GALXAI/docs/wiki/Home.md) — Overview, GALX-to-HEAV3NS translation matrix, and navigation guide.
- [**Getting Started & Developer Guide**](file:///Users/bozoegg/Desktop/GALXAI/docs/wiki/Getting-Started-and-Developer-Guide.md) — Local development workflow, programmatic Rust SDK usage, HTTP gateway testing, and adding new capabilities.
- [**Federation, Shards & Workload Pools**](file:///Users/bozoegg/Desktop/GALXAI/docs/wiki/Federation-Shards-and-Pools.md) — How shards participate in multiple pools, capability vs. load separation, selection policies, and cooldown mechanics.
- [**Durable Execution & R2 Storage Layout**](file:///Users/bozoegg/Desktop/GALXAI/docs/wiki/Durable-Execution-and-R2-Storage-Layout.md) — Transactional outbox, queue claim idempotency, R2 directory structure, immutable event segments, and SHA-256 manifest verification.
- [**FAQ & Troubleshooting**](file:///Users/bozoegg/Desktop/GALXAI/docs/wiki/FAQ-and-Troubleshooting.md) — Common questions, diagnostic checklist, and error resolution matrix.

---

## 3. Architecture Decision Records (`docs/adr/`)

Formal records of significant architectural decisions and trade-offs:

- [**ADR Index**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/README.md)
- [**ADR-0001: Federated BYOK Shard & Workload Pool Architecture**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0001-federated-byok-shard-and-pool-architecture.md)
- [**ADR-0002: Durable Execution Runs & Transactional Outbox Pattern**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0002-durable-execution-runs-and-transactional-outbox.md)
- [**ADR-0003: Tenant-Bound AES-256-GCM Credential Encryption with AAD**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0003-tenant-bound-aead-credential-encryption.md)
- [**ADR-0004: R2 Immutable Event Segments & Result Manifest Durability**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0004-r2-immutable-event-segments-and-manifest-durability.md)
- [**ADR-0005: `UNKNOWN` Run State & No Unsafe Retry on Upstream Timeout**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0005-unknown-run-state-and-no-unsafe-retry-on-timeout.md)
- [**ADR-0006: Joy-Zoning v10, DDD Specifications & Poison-Resilient State**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0006-joy-zoning-v10-ddd-and-poison-resilient-state.md)

---

## 4. Incident Post-Mortems (`docs/post-mortems/`)

Blameless root-cause analyses of failure modes and the engineering controls built to prevent recurrence:

- [**Post-Mortems Index**](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/README.md)
- [**PM-001: Duplicate Paid Inference on Upstream Provider Timeout**](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/PM-001-duplicate-paid-inference-on-upstream-timeout.md)
- [**PM-002: Lost Execution Runs Between Ledger Commit and Queue Dispatch**](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/PM-002-lost-runs-between-ledger-commit-and-queue-dispatch.md)
- [**PM-003: AES-GCM Deterministic Nonce Reuse Risk on Identical Revisions**](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/PM-003-aes-gcm-deterministic-nonce-reuse-on-same-revision.md)
- [**PM-004: Leaked Shard Concurrency Leases & RwLock Poison Cascade**](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/PM-004-leaked-shard-leases-and-rwlock-poison-cascade.md)
- [**PM-005: Stale Capability Evidence Admission & 429 Rate-Limit Thrashing**](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/PM-005-stale-capability-admission-and-rate-limit-thrashing.md)

---

## 5. Operational Playbooks (`docs/playbooks/`)

Standard operating procedures (SOPs) and runbooks for on-call engineers:

- [**Playbooks Index**](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/README.md)
- [**PB-001: Reconciling `UNKNOWN` and Stalled Execution Runs**](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-001-reconciling-unknown-and-stalled-runs.md)
- [**PB-002: Shard Credential Rotation & Emergency Revocation**](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-002-shard-credential-rotation-and-emergency-revocation.md)
- [**PB-003: Handling Provider Rate Limits (429) & Pool Capacity Exhaustion (503)**](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-003-handling-provider-rate-limits-and-pool-exhaustion.md)
- [**PB-004: Flushing the Transactional Outbox & Dispatch Queue Recovery**](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-004-flushing-transactional-outbox-and-queue-recovery.md)
- [**PB-005: Joy-Zoning Architectural Audit & JoyRide Cache Operations**](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-005-joy-zoning-audit-and-joyride-cache-operations.md)

