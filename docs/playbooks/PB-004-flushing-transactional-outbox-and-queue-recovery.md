<!-- [LAYER: UI] -->

# PB-004: Flushing the Transactional Outbox & Dispatch Queue Recovery

- **Playbook ID**: PB-004
- **Related ADR / Post-Mortem**: [ADR-0002](../adr/ADR-0002-durable-execution-runs-and-transactional-outbox.md), [PM-002](../post-mortems/PM-002-lost-runs-between-ledger-commit-and-queue-dispatch.md)
- **Target Audience**: On-Call SRE / Platform Engineering

---

## Triage at a glance

| Signal | Required safety invariant |
|---|---|
| Runs remain reserved or committed outbox entries have not reached the dispatch queue. | Dispatch only committed entries and preserve idempotent execution claims. |

## Remediation steps

Follow the ordered procedure in this playbook. Record the affected tenant and run identifiers, inspect persisted evidence before mutation, and stop if the provider outcome or ownership boundary is ambiguous.

## 1. Symptoms

- Runs appear in `GET /v1/runs` with `status: "RESERVED"` and `attempt_id: null`.
- `fabric.ledger.pending_outbox_entries()` returns a non-empty list of [`OutboxDispatchEntry`](../../src/domain/run.rs#L122-L128) records with `dispatched == false`.

---

## 2. Recovery Procedure

### Step 1: Inspect Pending Outbox Entries
```rust
let pending = fabric.ledger.pending_outbox_entries();
println!("Pending undispatched outbox entries: {}", pending.len());
for entry in &pending {
    println!(
        "  entry_id={} tenant_id={} run_id={} created_at={}",
        entry.entry_id, entry.tenant_id, entry.run_id, entry.created_at
    );
}
```

### Step 2: Flush Outbox to `DispatchQueue`
Invoke [`HeavensFabric::flush_pending_outbox`](../../src/execution.rs#L254-L271):

```rust
let flushed_count = fabric.flush_pending_outbox()?;
println!("Flushed {} outbox entries to DispatchQueue", flushed_count);
```

- Every flushed entry atomically transitions its `OutboxDispatchEntry.dispatched` flag to `true`, transitions the `ExecutionRun` from `RESERVED` to `DISPATCHED`, and enqueues `QueueMessage { tenant_id, run_id }`.
- Safe to call concurrently: `mark_outbox_dispatched` guards against duplicate enqueues via `FabricError::DuplicateExecutionClaim`.

### Step 3: Drain `DispatchQueue` via Runner Workers
```rust
while let Some(settled_run) = fabric.process_next_queue_item()? {
    println!(
        "Completed queued run {} with status {:?}",
        settled_run.run_id, settled_run.status
    );
}
```

## Verification

Confirm the original symptom is absent, state and leases are consistent, and no unsafe provider attempt was added. Regression coverage: `test_06_duplicate_submission_returns_original_run_and_prevents_double_execution and test_16_runner_restart_recovery_and_live_stream_hub_delivery` in [`tests/acceptance.rs`](../../tests/acceptance.rs).
