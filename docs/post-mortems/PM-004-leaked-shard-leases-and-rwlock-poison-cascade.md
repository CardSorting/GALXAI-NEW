<!-- [LAYER: UI] -->

# PM-004: Leaked Shard Concurrency Leases & RwLock Poison Cascade

- **Incident ID**: PM-004
- **Severity**: SEV-2 (Pool Capacity Starvation & Multi-Tenant Availability Risk)
- **Status**: Resolved & Verified by Automated Regression Test
- **Related ADR**: [ADR-0006](../adr/ADR-0006-joy-zoning-v10-ddd-and-poison-resilient-state.md)
- **Related Playbook**: [PB-003](../playbooks/PB-003-handling-provider-rate-limits-and-pool-exhaustion.md), [PB-005](../playbooks/PB-005-joy-zoning-audit-and-joyride-cache-operations.md)

---

## Summary

Two availability hazards were identified during stress and resilience audits:
1. **Leaked Concurrency Leases**: When a shard is configured with a tight concurrency limit (e.g., `max_concurrency = 1` or `2`) and a runner worker crashes mid-execution before calling `PoolCoordinatorDO::release_lease`, the `lease_id` remains in `coord.active_pool_leases` and `shard.active_leases`. Subsequent submissions fail indefinitely with `503 Service Unavailable` (`NoAvailableCapacity`).
2. **RwLock Poison Cascade & Unbounded Failure History**: If a thread panics while holding a `std::sync::RwLock` write guard, unguarded `.unwrap()` calls on lock guards panic all subsequent requests. Furthermore, repeated rate-limit failures appended to `shard.failure_history` without a cap could grow memory without bound.

---

## Root cause

1. **Lease Lifecycle Coupling**: In-flight leases relied solely on the happy/error return path of `execute_queued_run` to invoke `release_lease`. An abrupt worker crash bypassed the epilogue.
2. **Unbounded Vec & Poison Propagation**: `failure_history: Vec<FailureRecord>` lacked a ring-buffer eviction cap, and standard library `RwLock` poisons on panic unless explicitly recovered via `PoisonError::into_inner()`.

---

## 3. Engineering Resolution

1. **Lease TTL Sweep (`PoolCoordinatorDO::sweep_expired_leases`)**:
   - Added [`PoolCoordinatorDO::sweep_expired_leases(max_age_secs)`](../../src/federation.rs#L313-L336), which scans `active_pool_leases` for leases where `lease.acquired_at <= Utc::now() - Duration::seconds(max_age_secs)`, removes them from both the pool coordinator and the underlying `Shard::active_leases` in `D1Ledger`, and returns the count of reclaimed leases.
2. **Automatic Lease Release During `recover_stalled_runs`**:
   - [`HeavensFabric::recover_stalled_runs`](../../src/execution.rs#L530-L533) automatically releases the `lease_id` on `PoolCoordinatorDO` for any claimed run that was interrupted by a runner restart.
3. **Poison-Resilient `SharedState<T>` & Bounded Failure History**:
   - Implemented [`SharedState<T>`](../../src/plumbing/sync.rs#L16-L70) in `src/plumbing/sync.rs` to recover poisoned locks while tracking `poison_recovery_count()`, and added a smell check in [`validate_joy_zoning`](../../src/plumbing/joy_zoning.rs#L272-L286).
   - Added [`MAX_SHARD_FAILURE_HISTORY = 64`](../../src/domain/shard.rs#L12) and [`Shard::record_failure`](../../src/domain/shard.rs#L121-L127).

---

## Action items

- [x] Retain lease TTL recovery and poison-resilient synchronization; monitor the recovery counter.
- [ ] Validate the relevant invariant with production telemetry before describing it as a production outcome. Current repository evidence is test or simulation evidence.

## Lessons learned

- Worker failure and lock poisoning need bounded recovery paths; cleanup must cover both coordinator and ledger state.
- Keep incident records linked to an operator procedure and regression evidence.

## 4. Verification

- Lease TTL sweep is verified in [`test_15_edge_cases_validation_revocation_rotation_and_outbox_recovery`](../../tests/acceptance.rs#L1242-L1275).
- Stalled run lease release is verified in [`test_16_runner_restart_recovery_and_live_stream_hub_delivery`](../../tests/acceptance.rs#L1436-L1469).
