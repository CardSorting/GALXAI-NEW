<!-- [LAYER: INFRASTRUCTURE] -->

# PB-004: Flushing the Transactional Outbox & Dispatch Queue Recovery

- **Playbook ID**: PB-004
- **Related ADR / Post-Mortem**: [ADR-0002](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0002-durable-execution-runs-and-transactional-outbox.md), [PM-002](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/PM-002-lost-runs-between-ledger-commit-and-queue-dispatch.md)
- **Target Audience**: On-Call SRE / Platform Engineering

---

## 1. Symptoms

- Runs appear in `GET /v1/runs` with `status: "RESERVED"` and `attempt_id: null`.
- `fabric.ledger.pending_outbox_entries()` returns a non-empty list of [`OutboxDispatchEntry`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L122-L128) records with `dispatched == false`.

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
Invoke [`HeavensFabric::flush_pending_outbox`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs#L254-L271):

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

