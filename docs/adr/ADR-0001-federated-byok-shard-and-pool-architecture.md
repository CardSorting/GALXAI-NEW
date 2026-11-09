<!-- [LAYER: CORE] -->

# ADR-0001: Federated BYOK Shard & Workload Pool Architecture

- **Status**: Accepted
- **Date**: 2026-11-07
- **Supersedes / Aligns From**: GALXAI Federation & ADR-0126 (Capability-Aware Shard Assignment)
- **Implementation**: [`src/domain/shard.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs), [`src/domain/pool.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/pool.rs), [`src/federation.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs)

---

## 1. Context

In the original `GALXAI` platform, shards represented platform-managed accounts or physical worker nodes (e.g., OptiPlex fleets) organized into pools under a centralized federation coordinator. Notably, GALXAI ADR-0126 established two foundational principles:
1. **Fresh Capability Evidence**: Possessing an account/key is not proof that every model or capability is accessible; admission requires fresh model evidence.
2. **Eligibility vs. Load Separation**: Routing must distinguish between shards that are incapable of serving a workload and shards that are capable but temporarily rate-limited or at capacity.

For the HEAV3NS Cloud Fabric V1, our constraints changed:
- Customers supply their own API keys (**BYOK**) for external providers (`OpenAI`, `Anthropic`, `Google`).
- There is no local hardware inference fleet in V1; coordination runs on Cloudflare Workers, Durable Objects, and D1.
- A single customer API key often needs to serve multiple distinct workloads (e.g., reasoning, low-latency chat, code/tool generation) with different concurrency limits and provider fallback orders, while **never** being shared across different tenants.

---

## 2. Decision

1. **Tenant-Owned Shards ([`Shard`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L76-L88))**:
   - Every `Shard` has an immutable `tenant_id` owner, a `ProviderKind`, an `EncryptedCredential`, a `max_concurrency` limit, `active_leases`, `cooldown_until`, and a map of `model_id -> ModelEvidence`.
   - [`Shard::supports`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L90-L100) enforces fresh capability evidence (`ModelEvidence::is_fresh_at(now)`) before any request is considered eligible.
2. **Workload-Specific Logical Pools ([`WorkloadPool`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/pool.rs#L28-L37))**:
   - Pools reference `shard_ids` rather than owning credentials directly. A single `Shard` can participate in multiple `WorkloadPool`s belonging to the same tenant.
   - [`D1Ledger::upsert_pool`](file:///Users/bozoegg/Desktop/GALXAI/src/ledger.rs#L86-L111) verifies that every referenced `shard_id` belongs to `pool.tenant_id`, preventing accidental cross-tenant credential pooling.
3. **Per-Pool Durable Object Coordination ([`PoolCoordinatorDO`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L119-L124))**:
   - Keyed by `(tenant_id, pool_id)`.
   - Evaluates capability eligibility first (`FabricError::UnsupportedCapability` -> `HTTP 422`) and capacity/cooldown availability second (`FabricError::NoAvailableCapacity` -> `HTTP 503`).
   - Applies configurable [`SelectionPolicy`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/pool.rs#L21-L25) (`LeastLoaded`, `ProviderPreference`, `RoundRobin`) and issues exclusive [`Lease`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/pool.rs#L11-L18) reservations.
4. **Federated Pool Directory ([`FederationRouter`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L342-L345))**:
   - Resolves tenant workloads across compatible pools ordered by capability overlap, falling back across pools if a pool is at capacity.

---

## 3. Consequences

- **Positive**:
  - Preserves GALXAI's battle-tested capability-aware routing and lease model without requiring physical worker infrastructure.
  - Allows a single encrypted API key to participate in multiple workload pools with zero credential duplication.
  - Provides unambiguous error semantics (`422` vs. `503`) to API callers.
- **Negative / Trade-offs**:
  - Lease release must be guaranteed on all terminal and error paths (mitigated by explicit `release_lease` on error/completion plus `PoolCoordinatorDO::sweep_expired_leases` and `recover_stalled_runs`).

