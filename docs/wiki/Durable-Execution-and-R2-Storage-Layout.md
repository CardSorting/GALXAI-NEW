<!-- [LAYER: UI] -->

# Execution Recovery Model & Artifact Layout

> **Implementation boundary:** This page describes the run/outbox and artifact contract as modeled in Rust. `D1Ledger`, `DispatchQueue`, and `R2ObjectStore` currently use process-local state. They do not survive process termination and are not Cloudflare services. The local restart-recovery tests exercise explicit recovery paths over retained test objects, not persistence across a real restart.

## 1. The Transactional Outbox Pattern (`D1Ledger` -> `DispatchQueue`)

A classic distributed systems failure occurs when a service writes a job record to its database and crashes right before publishing the message to the queue, leaving the job permanently orphaned in `RESERVED` state.

`galxai` eliminates this gap using a **Transactional Outbox** in [`D1Ledger`](../../src/ledger.rs#L226-L315):

1. [`D1Ledger::commit_reservation_and_outbox`](../../src/ledger.rs#L226-L270) atomically updates the `ExecutionRun` to `RunStatus::Reserved` (recording `pool_id`, `shard_id`, `lease_id`, `provider`) **and** appends an `OutboxDispatchEntry { entry_id, run_id, tenant_id, created_at, dispatched: false }` under the same write lock.
2. [`D1Ledger::mark_outbox_dispatched`](../../src/ledger.rs#L272-L305) atomically claims `item.dispatched = true` and transitions the run to `RunStatus::Dispatched` **before** calling `DispatchQueue::enqueue`.
3. If a worker crashes between step 1 and step 2, [`HeavensFabric::flush_pending_outbox`](../../src/execution.rs#L254-L271) (also called automatically by `recover_stalled_runs`) scans `pending_outbox_entries()`, claims each undispatched entry, and enqueues it without risk of double-enqueuing.

---

## 2. Queue Minimalism & Atomic Execution Claims

An external at-least-once queue would be able to deliver the same `QueueMessage` more than once. The current `DispatchQueue` is an in-memory `VecDeque`; duplicate-claim handling is exercised by tests, but Cloudflare queue delivery behavior is not.

- **Minimal Queue Payload**: [`QueueMessage`](../../src/execution.rs#L16-L19) carries only `{ tenant_id, run_id }`. Prompts live in R2 (`input.json`) and API keys remain encrypted in `D1Ledger`.
- **Atomic Claim Guard**: At the start of [`HeavensFabric::execute_queued_run`](../../src/execution.rs#L287-L293), the runner calls [`D1Ledger::claim_execution(tenant_id, run_id)`](../../src/ledger.rs#L318-L343).
  - If `run.attempt_id.is_some()` or `run.status != RunStatus::Dispatched`, `claim_execution` rejects the duplicate delivery with `FabricError::DuplicateExecutionClaim`.
  - Otherwise, it assigns a fresh `attempt_id` (`att_<uuid>`) and transitions the run to `RunStatus::Streaming`.

---

## 3. R2 Object Hierarchy & Immutable Event Segments

The local artifact model stores run artifacts in [`R2ObjectStore`](../../src/storage.rs) under a tenant-scoped key prefix:

```text
tenants/
  {tenant_id}/
    runs/
      {run_id}/
        input.json              # Vec<ChatMessage> submitted by the tenant
        events/
          000001.json           # RunEvent { id: 1, event: "run.started", ... }
          000002.json           # RunEvent { id: 2, event: "response.delta", ... }
          000003.json           # RunEvent { id: 3, event: "response.delta", ... }
          000004.json           # RunEvent { id: 4, event: "run.completed", ... }
        result.json             # NormalizedResult (output_text, tool_calls, usage)
        manifest.json           # ResultManifest (SHA-256 checksums, segment keys, usage)
```

### Key Properties
1. **Zero-Padded Lexicographical Ordering**: Event segment keys are formatted via `format!("tenants/{tenant_id}/runs/{run_id}/events/{seq:06}.json")` ([`R2ObjectStore::event_segment_key`](../../src/storage.rs#L27-L29)), ensuring lexicographical key sorting matches chronological event sequence order.
2. **Conditional Write Immutability (`put_if_absent`)**: [`R2ObjectStore::store_event_segment`](../../src/storage.rs#L87-L98) uses `put_if_absent` so once an event segment is persisted, it can never be overwritten.
3. **Cryptographic Integrity (`ResultManifest`)**: [`R2ObjectStore::store_result_and_manifest`](../../src/storage.rs#L132-L174) computes hex-encoded SHA-256 checksums (`input_checksum_sha256` and `result_checksum_sha256`) over the exact serialized bytes of `input.json` and `result.json`.

