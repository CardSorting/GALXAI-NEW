<!-- [LAYER: CORE] -->

# HEAV3NS Knowledgebase

The **HEAV3NS Knowledgebase** provides comprehensive, implementation-verified technical documentation for the `galxai` crate. Every concept, data structure, state transition, cryptographic primitive, and API endpoint documented here maps directly to the Rust implementation in `src/`.

---

## Knowledgebase Articles

| ID | Article | Primary Code Modules | Summary |
| :--- | :--- | :--- | :--- |
| **KB-01** | [**System Architecture & Three-Plane Design**](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/01-system-architecture.md) | [`lib.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/lib.rs), [`execution.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs), [`federation.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs) | Control, Execution, and Durability/Delivery planes; Cloudflare Workers/DO/D1/Queues/R2 substrate mapping; end-to-end sequence flow. |
| **KB-02** | [**Domain Model, Aggregates & State Machine**](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/02-domain-model-and-state-machine.md) | [`src/domain/`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/mod.rs) | Pure DDD Aggregates (`Shard`, `WorkloadPool`, `ExecutionRun`), 14-state `RunStatus` transitions, `Specification<T>` rules, and `FabricDomainEvent`. |
| **KB-03** | [**Security, Cryptography & Tenant Isolation**](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/03-security-and-tenant-isolation.md) | [`crypto.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/crypto.rs), [`plumbing/crypto.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/crypto.rs), [`domain/identity.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/identity.rs) | Per-tenant key derivation, `AES-256-GCM` with `tenant/shard/rev` AAD, UUIDv4 nonces, secret serialization redaction, and multi-tenant isolation boundaries. |
| **KB-04** | [**HTTP API Reference & Delivery Modes**](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/04-api-reference-and-delivery-modes.md) | [`api.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/api.rs), [`storage.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/storage.rs) | Complete REST & SSE contract, Mode A (live `StreamHubDO`) vs. Mode B (R2 segment replay via `Last-Event-ID`), and HTTP error codes. |
| **KB-05** | [**JoyRide Execution Cache & Joy-Zoning v10**](file:///Users/bozoegg/Desktop/GALXAI/docs/knowledgebase/05-joyride-cache-and-joy-zoning.md) | [`core/joyride/`](file:///Users/bozoegg/Desktop/GALXAI/src/core/joyride/mod.rs), [`plumbing/joy_zoning.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/joy_zoning.rs), [`plumbing/sync.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/sync.rs) | Hot execution cache budgets, canonical SHA-256 keys, `SharedState<T>` poison recovery, and 5-layer Joy-Zoning architectural linting. |

---

## Architectural Invariants

1. **Zero Cross-Tenant Credential Sharing**: Every `Shard` belongs to exactly one `tenant_id`. A `WorkloadPool` can only reference shards owned by the same `tenant_id` (enforced by [`D1Ledger::upsert_pool`](file:///Users/bozoegg/Desktop/GALXAI/src/ledger.rs#L86-L111)).
2. **Fresh Capability Evidence Required Before Admission**: Possessing a provider API key does not imply access to every model. [`Shard::supports`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L90-L100) checks `ModelEvidence::is_fresh_at(now)` and verifies that all required capabilities are present.
3. **Eligibility vs. Load Separation**: [`PoolCoordinatorDO::acquire_lease`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L136-L255) distinguishes unsupported capabilities (`FabricError::UnsupportedCapability` -> `HTTP 422`) from transient capacity/cooldown exhaustion (`FabricError::NoAvailableCapacity` -> `HTTP 503`).
4. **Execution Survives Client Disconnection**: The user's browser or HTTP client is a subscriber to an `ExecutionRun`, never its owner. Disconnecting from `/v1/runs/:run_id/events` does not abort execution or lose output segments.
5. **No Blind Retry of Ambiguous Paid Inference**: If an upstream provider times out after request transmission, or a runner crashes while a run is `STREAMING` without a persisted `result.json`, the run transitions to `RunStatus::Unknown` rather than re-enqueueing a duplicate billable request.

