<!-- [LAYER: UI] -->

# Federation, Shards & Workload Pools

> **Implementation boundary:** Shard, pool, routing, and lease behavior is implemented in a single Rust process. `D1Ledger` is backed by process-local memory, and no Cloudflare Durable Object or live provider integration is present.

## 1. Why Shards and Pools Are Separate

In a naive inference router, credentials are grouped into a single per-provider bucket. That design breaks down when a single API key (e.g., an OpenAI Enterprise key) supports multiple models (`gpt-4o`, `gpt-4o-mini`) across distinct workloads (deep reasoning vs. fast autocomplete vs. tool-calling code generation) that require **different concurrency limits, different provider fallback preferences, and independent rate-limit cooldowns**.

In `galxai`:
- A **[`Shard`](../../src/domain/shard.rs#L76-L88)** is the **authority for the provider connection**: it owns the encrypted credential, `max_concurrency`, `active_leases`, `cooldown_until`, and `model_evidence`.
- A **[`WorkloadPool`](../../src/domain/pool.rs#L28-L37)** is a **logical routing policy** that references `shard_ids` within the same tenant.

```mermaid
flowchart LR
    subgraph TenantA["Tenant A Boundary"]
        subgraph Pools["Logical Workload Pools"]
            PR["Reasoning Pool\n(Policy: ProviderPreference [Anthropic, OpenAI])"]
            PF["Fast Inference Pool\n(Policy: LeastLoaded)"]
            PC["Code Generation Pool\n(Policy: RoundRobin)"]
        end

        subgraph Shards["Tenant-Owned Shards"]
            S1["Shard A1: OpenAI\nModels: gpt-4o\nCaps: reasoning, low_latency, tools_and_code"]
            S2["Shard A2: Anthropic\nModels: claude-3-7-sonnet\nCaps: reasoning, tools_and_code"]
        end

        PR --> S1
        PR --> S2
        PF --> S1
        PC --> S1
        PC --> S2
    end
```

Notice that `Shard A1` can participate in multiple pools without duplicating its credential record in the in-memory ledger model. The single-process lease logic enforces the configured `max_concurrency` across those pools; this does not establish distributed concurrency enforcement.

---

## 2. Capability Discovery vs. Load Eligibility (GALX ADR-0126 Alignment)

Following GALXAI's ADR-0126 capability-aware shard assignment, [`PoolCoordinatorDO::acquire_lease`](../../src/federation.rs#L136-L255) evaluates shards in **two strictly separated phases**:

### Phase 1: Capability & Freshness Matching
For each `shard_id` in `pool.shard_ids`:
1. If the request specified a `provider_filter`, verify `shard.provider == provider_filter`.
2. Compute `all_caps = union(pool.required_capabilities, request.required_capabilities)`.
3. Verify `shard.supports(model, &all_caps, now)`:
   - `shard.model_evidence.get(model)` must exist.
   - `evidence.is_fresh_at(now)` must be `true` (`expires_at` is `None` or `now < expires_at`).
   - All `all_caps` must be present in `evidence.capabilities`.

If **zero** shards in the pool pass Phase 1, `acquire_lease` immediately returns `FabricError::UnsupportedCapability` (`HTTP 422 Unprocessable Entity`).

### Phase 2: Availability, Cooldown & Capacity Filtering
For shards that passed Phase 1 (`capability_matched_any = true`):
1. Check pool-scoped cooldown (`coord.pool_shard_cooldowns.get(shard_id)`).
2. Check shard-level availability (`shard.is_available_at(now)` — must not be `Revoked`, and any `cooldown_until` must have elapsed).
3. Check shard concurrency capacity (`shard.active_leases.len() < shard.max_concurrency`).

If Phase 1 matched at least one shard, but **zero** shards pass Phase 2 (or `coord.active_pool_leases.len() >= pool.max_pool_concurrency`), `acquire_lease` returns `FabricError::NoAvailableCapacity` (`HTTP 503 Service Unavailable`).

---

## 3. Federation Router Pool Resolution (`FederationRouter::route_and_reserve`)

When a tenant submits a run via `POST /v1/runs`:
1. **Explicit Pool Routing**: If `req.pool_id` is provided, [`FederationRouter::route_and_reserve`](../../src/federation.rs#L367-L437) validates tenant ownership of that pool, checks `pool.supported_models`, and delegates directly to that pool's `PoolCoordinatorDO`.
2. **Automatic Federated Pool Discovery**: If `req.pool_id` is `None`:
   - `FederationRouter` fetches all pools owned by `tenant_id`.
   - Candidate pools are sorted deterministically by **capability overlap count** (pools whose `required_capabilities` match the most `req.required_capabilities` come first), tie-breaking lexicographically by `pool_id`.
   - It iterates through candidate pools until a `PoolCoordinatorDO` grants a `(Lease, Shard)`.
   - If at least one pool had capability support (`saw_capability_match = true`) but all were at capacity or in cooldown, it returns `FabricError::NoAvailableCapacity` (`503`); otherwise it returns `FabricError::UnsupportedCapability` (`422`).

