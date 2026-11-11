<!-- [LAYER: UI] -->

# PB-003: Handling Provider Rate Limits (`429`) & Pool Capacity Exhaustion (`503`)

- **Playbook ID**: PB-003
- **Related ADR / Post-Mortem**: [ADR-0001](../adr/ADR-0001-federated-byok-shard-and-pool-architecture.md), [PM-004](../post-mortems/PM-004-leaked-shard-leases-and-rwlock-poison-cascade.md), [PM-005](../post-mortems/PM-005-stale-capability-admission-and-rate-limit-thrashing.md)
- **Target Audience**: On-Call SRE / Capacity Engineering

---

## Triage at a glance

| Signal | Required safety invariant |
|---|---|
| Requests fail with `503 no_available_capacity` or repeated provider `429` responses. | Keep capability eligibility separate from capacity and cooldown; preserve tenant scoping. |

## Remediation steps

Follow the ordered procedure in this playbook. Record the affected tenant and run identifiers, inspect persisted evidence before mutation, and stop if the provider outcome or ownership boundary is ambiguous.

## 1. Diagnosing `503 Service Unavailable` (`no_available_capacity`)

When `POST /v1/runs` returns `503 Service Unavailable` (`FabricError::NoAvailableCapacity`), capability matching succeeded (at least one shard supports the requested model and capabilities), but admission was blocked by one of four conditions:

1. **Pool Concurrency Limit Reached**: `coord.active_lease_count() >= pool.max_pool_concurrency`.
2. **Shard Concurrency Limit Reached**: All capability-matched shards have `shard.active_leases.len() >= shard.max_concurrency`.
3. **Shard or Pool Rate-Limit Cooldown Active**: Upstream returned `429 Too Many Requests` and placed the shard into a 60-second `ShardAvailability::Cooldown` (`cooldown_until > Utc::now()`).
4. **Leaked Leases from Crashed Runner**: A runner worker crashed without releasing its `Lease`.

---

## 2. Triage Procedure

### Step 1: Inspect Tenant Shards & Failure History
Query `GET /v1/shards` (or `fabric.ledger.list_shards_for_tenant(tenant_id)`):

```rust
for shard in fabric.ledger.list_shards_for_tenant(tenant_id) {
    println!(
        "shard={} availability={:?} cooldown_until={:?} active_leases={}/{} failures={}",
        shard.shard_id,
        shard.availability,
        shard.cooldown_until,
        shard.active_leases.len(),
        shard.max_concurrency,
        shard.failure_history.len()
    );
}
```

### Step 2: Sweep Expired / Leaked Concurrency Leases
If `active_leases` are non-empty but no runs are actively `STREAMING` or `DISPATCHED`, sweep stale leases on the pool coordinator using [`PoolCoordinatorDO::sweep_expired_leases`](../../src/federation.rs#L313-L336):

```rust
let coord = fabric.router.get_or_create_coordinator(tenant_id, pool_id);
// Sweep leases older than 120 seconds
let reclaimed = coord.sweep_expired_leases(120);
println!("Reclaimed {} expired leases in pool {}", reclaimed, pool_id);
```

### Step 3: Mitigate Upstream 429 Rate-Limit Storms
If `shard.failure_history` shows repeated `was_rate_limit: true` entries:
1. **Add Secondary BYOK Shards or Multi-Provider Fallback**:
   - Register an additional shard (e.g., a second OpenAI key or an Anthropic/Google shard) via `POST /v1/shards`.
   - Update the `WorkloadPool` via `POST /v1/pools` to include both `shard_ids` with `SelectionPolicy::LeastLoaded` or `SelectionPolicy::ProviderPreference`.
2. **Apply Pool-Scoped Cooldown (Optional)**:
   - If a shard is only rate-limited for a specific high-throughput pool, use `coord.report_shard_rate_limit(tenant_id, shard_id, cooldown_secs, reason, true)` (`pool_scoped_only = true`) so other low-volume pools can still use the shard.

## Verification

Confirm the original symptom is absent, state and leases are consistent, and no unsafe provider attempt was added. Regression coverage: `test_03_multiple_providers_and_pools_selection and test_05_provider_rate_limit_triggers_shard_cooldown` in [`tests/acceptance.rs`](../../tests/acceptance.rs).
