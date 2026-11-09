<!-- [LAYER: CORE] -->

# ADR-0002: Durable Execution Runs & Transactional Outbox Pattern

- **Status**: Accepted
- **Date**: 2026-11-07
- **Implementation**: [`src/domain/run.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs), [`src/ledger.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/ledger.rs), [`src/execution.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs)

---

## 1. Context

When building an inference gateway, coupling the execution of an LLM request to the caller's HTTP connection creates three severe reliability problems:
1. **Client Disconnect Loss**: If a user refreshes their browser or loses mobile connectivity during a 45-second reasoning call, the paid inference output is lost.
2. **Dual-Write Orphan Hazard**: If the API gateway commits a run and shard reservation to D1 and crashes before enqueuing the message to Cloudflare Queues, the run hangs forever in `RESERVED` and leaks a shard concurrency slot.
3. **At-Least-Once Duplicate Execution**: Cloudflare Queues guarantee at-least-once delivery. If a queue message is delivered twice, two runner workers could execute the same paid inference request twice.

---

## 2. Decision

1. **First-Class `ExecutionRun` Aggregate**:
   - Every `POST /v1/runs` request creates a durable [`ExecutionRun`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L102-L119) governed by the 14-state [`RunStatus`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L14-L29) state machine.
   - Duplicate submissions with the same `(tenant_id, idempotency_key)` return the existing `ExecutionRun` via [`D1Ledger::create_or_get_idempotent_run`](file:///Users/bozoegg/Desktop/GALXAI/src/ledger.rs#L140-L188) without re-allocating a lease or re-enqueuing.
2. **Transactional Outbox (`OutboxDispatchEntry`)**:
   - [`D1Ledger::commit_reservation_and_outbox`](file:///Users/bozoegg/Desktop/GALXAI/src/ledger.rs#L226-L270) commits the `RunStatus::Reserved` state, shard lease metadata, and an [`OutboxDispatchEntry`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L122-L128) in a single atomic state mutation.
   - [`D1Ledger::mark_outbox_dispatched`](file:///Users/bozoegg/Desktop/GALXAI/src/ledger.rs#L272-L305) claims the outbox entry (`dispatched = true`) and transitions the run to `RunStatus::Dispatched` before placing [`QueueMessage { tenant_id, run_id }`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs#L16-L19) onto `DispatchQueue`.
   - [`HeavensFabric::flush_pending_outbox`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs#L254-L271) recovers any uncommitted outbox entries on restart.
3. **Atomic Execution Claim (`claim_execution`)**:
   - Before invoking a provider adapter, the runner worker calls [`D1Ledger::claim_execution`](file:///Users/bozoegg/Desktop/GALXAI/src/ledger.rs#L318-L343), which verifies `run.attempt_id.is_none() && run.status == RunStatus::Dispatched`, stamps a unique `attempt_id`, and transitions the run to `RunStatus::Streaming`.
   - Any duplicate queue delivery fails immediately with `FabricError::DuplicateExecutionClaim`.

---

## 3. Consequences

- **Positive**:
  - Complete immunity to client disconnects; the HTTP caller is merely a subscriber to the `ExecutionRun`.
  - Zero lost runs between database commit and queue publication.
  - At-least-once queue delivery is converted into **at-most-once provider invocation** per run.
- **Negative / Trade-offs**:
  - Requires two D1 state transitions during submission (`CREATED -> VALIDATING -> ROUTING -> RESERVED -> DISPATCHED`), adding minor control-plane bookkeeping overhead in exchange for strong durability.

