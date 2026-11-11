<!-- [LAYER: UI] -->

# PM-002: Lost Execution Runs Between Ledger Commit and Queue Dispatch

- **Incident ID**: PM-002
- **Severity**: SEV-1 (Silent Execution Drop & Leaked Concurrency Lease)
- **Status**: Resolved & Verified by Automated Regression Test
- **Related ADR**: [ADR-0002](../adr/ADR-0002-durable-execution-runs-and-transactional-outbox.md)
- **Related Playbook**: [PB-004](../playbooks/PB-004-flushing-transactional-outbox-and-queue-recovery.md)

---

## Summary

When a run submission acquires a shard concurrency lease in `PoolCoordinatorDO` and records `RunStatus::Reserved` in `D1Ledger`, it must subsequently enqueue a `QueueMessage` onto `DispatchQueue`. In a dual-write design without a transactional outbox, a worker interruption between the D1 commit and `queue.enqueue()` caused the run to remain stuck in `RESERVED` indefinitely—never executing and permanently holding a shard lease slot.

---

## 2. Timeline & Fault Sequence

1. Client submits `POST /v1/runs`.
2. `PoolCoordinatorDO::acquire_lease` reserves `lease_id` on `shard_a1`.
3. `D1Ledger` updates run status to `RESERVED`.
4. **Fault**: Worker process terminates or queue publication fails before `DispatchQueue::enqueue` completes (or the in-memory queue loses uncommitted items across a restart).
5. **Impact**: The run is never picked up by a runner worker, and `shard_a1` loses 1 unit of `max_concurrency`.

---

## Root cause

Database state mutation (`D1Ledger`) and message broker publication (`DispatchQueue`) are two separate infrastructure operations. Without an atomic outbox record in `D1Ledger` and an idempotent claim-before-enqueue protocol, a crash between the two operations leaves no durable recovery trail, while a naive retry risks enqueuing the same run twice if `submit_run` and `flush_pending_outbox` race.

---

## 4. Engineering Resolution

1. **Atomic Reservation + Outbox Commit**:
   - [`D1Ledger::commit_reservation_and_outbox`](../../src/ledger.rs#L226-L270) writes both the `RunStatus::Reserved` transition and an `OutboxDispatchEntry { dispatched: false, .. }` under a single write lock.
2. **Claim-Before-Enqueue (`mark_outbox_dispatched`)**:
   - Both [`HeavensFabric::submit_run`](../../src/execution.rs#L231-L247) and [`HeavensFabric::flush_pending_outbox`](../../src/execution.rs#L254-L271) call [`D1Ledger::mark_outbox_dispatched`](../../src/ledger.rs#L272-L305) **before** calling `self.queue.enqueue(...)`.
   - `mark_outbox_dispatched` atomically flips `entry.dispatched = true` and transitions `Reserved -> Dispatched`. If a concurrent caller already claimed the outbox entry, it returns `Err(FabricError::DuplicateExecutionClaim)`, preventing double-enqueue races.
3. **Unclaimed Run Queue Recovery (`ensure_dispatched_unclaimed`)**:
   - If the queue itself lost messages across a restart for a run that was `Reserved` or `Dispatched` with `attempt_id.is_none()`, [`HeavensFabric::recover_stalled_runs`](../../src/execution.rs#L507-L526) calls [`D1Ledger::ensure_dispatched_unclaimed`](../../src/ledger.rs#L438-L467) and re-enqueues the run if not already present in `DispatchQueue`.

---

## Action items

- [x] Keep reservation and outbox creation atomic; make outbox dispatch and restart recovery idempotent.
- [ ] Validate the relevant invariant with production telemetry before describing it as a production outcome. Current repository evidence is test or simulation evidence.

## Lessons learned

- Queue delivery and database commit are separate failure domains; recovery needs durable intent, not timing assumptions.
- Keep incident records linked to an operator procedure and regression evidence.

## 5. Verification

- Verified by Case B1 in [`test_16_runner_restart_recovery_and_live_stream_hub_delivery`](../../tests/acceptance.rs#L1346-L1468).

