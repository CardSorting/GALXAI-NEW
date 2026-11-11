<!-- [LAYER: UI] -->

# ADR-0001: Federated BYOK Shard & Workload Pool Architecture

- **Status**: Accepted
- **Date**: 2026-11-07
- **Supersedes / Aligns From**: GALXAI Federation & ADR-0126 (Capability-Aware Shard Assignment)
- **Implementation**: [`src/domain/shard.rs`](../../src/domain/shard.rs), [`src/domain/pool.rs`](../../src/domain/pool.rs), [`src/federation.rs`](../../src/federation.rs)

---

## Status

Accepted. Revisit this decision if its stated constraints or assumptions change.

**Implementation boundary:** This decision is implemented as domain rules and in-process Rust coordination. The workspace has no Cloudflare Durable Object, D1, secret-management, or live-provider adapter. Local tests do not establish distributed tenant isolation or production operation.

## Context

In the original `GALXAI` platform, shards represented platform-managed accounts or physical worker nodes (e.g., OptiPlex fleets) organized into pools under a centralized federation coordinator. Notably, GALXAI ADR-0126 established two foundational principles:
1. **Fresh Capability Evidence**: Possessing an account/key is not proof that every model or capability is accessible; admission requires fresh model evidence.
2. **Eligibility vs. Load Separation**: Routing must distinguish between shards that are incapable of serving a workload and shards that are capable but temporarily rate-limited or at capacity.

For the HEAV3NS design, the constraints changed:
- Customers supply their own API keys (**BYOK**) for external providers (`OpenAI`, `Anthropic`, `Google`).
- The intended deployment maps coordination to Workers, Durable Objects, queues, and persistent storage; this repository currently models those boundaries in one Rust process.
- A single customer API key often needs to serve multiple distinct workloads (e.g., reasoning, low-latency chat, code/tool generation) with different concurrency limits and provider fallback orders, while **never** being shared across different tenants.

---

## Decision

1. **Tenant-Owned Shards ([`Shard`](../../src/domain/shard.rs#L76-L88))**:
   - Every `Shard` has an immutable `tenant_id` owner, a `ProviderKind`, an `EncryptedCredential`, a `max_concurrency` limit, `active_leases`, `cooldown_until`, and a map of `model_id -> ModelEvidence`.
   - [`Shard::supports`](../../src/domain/shard.rs#L90-L100) enforces fresh capability evidence (`ModelEvidence::is_fresh_at(now)`) before any request is considered eligible.
2. **Workload-Specific Logical Pools ([`WorkloadPool`](../../src/domain/pool.rs#L28-L37))**:
   - Pools reference `shard_ids` rather than owning credentials directly. A single `Shard` can participate in multiple `WorkloadPool`s belonging to the same tenant.
   - [`D1Ledger::upsert_pool`](../../src/ledger.rs#L86-L111) verifies that every referenced `shard_id` belongs to `pool.tenant_id`, preventing accidental cross-tenant credential pooling.
3. **Per-Pool Coordinator Model ([`PoolCoordinatorDO`](../../src/federation.rs#L119-L124))**:
   - Keyed by `(tenant_id, pool_id)` in local process state; it is not a deployed Durable Object.
   - Evaluates capability eligibility first (`FabricError::UnsupportedCapability` -> `HTTP 422`) and capacity/cooldown availability second (`FabricError::NoAvailableCapacity` -> `HTTP 503`).
   - Applies configurable [`SelectionPolicy`](../../src/domain/pool.rs#L21-L25) (`LeastLoaded`, `ProviderPreference`, `RoundRobin`) and issues exclusive [`Lease`](../../src/domain/pool.rs#L11-L18) reservations.
4. **Federated Pool Directory ([`FederationRouter`](../../src/federation.rs#L342-L345))**:
   - Resolves tenant workloads across compatible pools ordered by capability overlap, falling back across pools if a pool is at capacity.

---

## Consequences

- **Positive**:
  - Preserves GALXAI's capability-aware routing and lease model for deterministic local execution and testing.
  - Allows a single encrypted API key to participate in multiple workload pools with zero credential duplication.
  - Provides unambiguous error semantics (`422` vs. `503`) to API callers.
- **Negative / Trade-offs**:
  - Process-local leases are volatile. Production use would require durable/distributed coordination, cross-process race testing, and validated lease recovery before the model could be treated as a service guarantee.

## Verification

The decision is covered by `cargo test` (test_02_multiple_keys_shard_selection, test_03_multiple_providers_and_pools_selection, and test_12_strict_tenant_isolation_boundary) and the applicable architecture checks. Run `npm run verify` before changing this decision or its implementation.
