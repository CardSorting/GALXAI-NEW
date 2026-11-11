<!-- [LAYER: UI] -->

# ADR-0002: Durable Execution Runs & Transactional Outbox Pattern

- **Status**: Accepted
- **Date**: 2026-11-07
- **Implementation**: [`src/domain/run.rs`](../../src/domain/run.rs), [`src/ledger.rs`](../../src/ledger.rs), [`src/execution.rs`](../../src/execution.rs)

---

## Status

Accepted. Revisit this decision if its stated constraints or assumptions change.

**Implementation boundary:** The run ledger and queue are process-local (`SharedState` collections and an in-memory `VecDeque`). The tests verify state transitions and recovery methods in the local model; they do not prove persistence across a process crash or atomic delivery across external D1 and Cloudflare Queues.

## Context

For a future inference gateway, coupling execution to the caller's HTTP connection creates reliability risks. This workspace models the safer state machine, but its volatile adapters do not provide crash durability:
1. **Client Disconnect Loss**: If a user refreshes their browser or loses mobile connectivity during a 45-second reasoning call, the paid inference output is lost.
2. **Dual-Write Orphan Hazard**: A future persistent ledger and external queue will need an outbox protocol so a crash between database commit and publication is recoverable.
3. **Duplicate Delivery Hazard**: A future at-least-once queue adapter must prevent duplicate workers from invoking a provider for an already claimed run.

---

## Decision

1. **First-Class `ExecutionRun` Aggregate**:
   - Every local `POST /v1/runs` request creates an [`ExecutionRun`](../../src/domain/run.rs#L102-L119) in the volatile ledger model, governed by the 14-state [`RunStatus`](../../src/domain/run.rs#L14-L29) state machine.
   - Duplicate submissions with the same `(tenant_id, idempotency_key)` return the existing `ExecutionRun` via [`D1Ledger::create_or_get_idempotent_run`](../../src/ledger.rs#L140-L188) without re-allocating a lease or re-enqueuing.
2. **Transactional Outbox (`OutboxDispatchEntry`)**:
   - [`D1Ledger::commit_reservation_and_outbox`](../../src/ledger.rs#L226-L270) commits the `RunStatus::Reserved` state, shard lease metadata, and an [`OutboxDispatchEntry`](../../src/domain/run.rs#L122-L128) in a single atomic state mutation.
   - [`D1Ledger::mark_outbox_dispatched`](../../src/ledger.rs#L272-L305) claims the outbox entry (`dispatched = true`) and transitions the run to `RunStatus::Dispatched` before placing [`QueueMessage { tenant_id, run_id }`](../../src/execution.rs#L16-L19) onto `DispatchQueue`.
   - [`HeavensFabric::flush_pending_outbox`](../../src/execution.rs#L254-L271) recovers any uncommitted outbox entries on restart.
3. **Atomic Execution Claim (`claim_execution`)**:
   - Before invoking a provider adapter, the runner worker calls [`D1Ledger::claim_execution`](../../src/ledger.rs#L318-L343), which verifies `run.attempt_id.is_none() && run.status == RunStatus::Dispatched`, stamps a unique `attempt_id`, and transitions the run to `RunStatus::Streaming`.
   - Any duplicate queue delivery fails immediately with `FabricError::DuplicateExecutionClaim`.

---

## Consequences

- **Positive**:
  - The local request lifecycle is decoupled from its HTTP subscriber while the process remains alive.
  - The outbox/claim methods exercise recovery and duplicate-claim behavior within the model.
  - This does not provide restart durability, atomic commit across an external database and queue, or an at-most-once billable provider guarantee.
- **Negative / Trade-offs**:
  - Requires multiple ledger state transitions during submission (`CREATED -> VALIDATING -> ROUTING -> RESERVED -> DISPATCHED`). The current implementation stores them only in process memory.

## Verification

The decision is covered by `cargo test` (test_06_duplicate_submission_returns_original_run_and_prevents_double_execution and test_16_runner_restart_recovery_and_live_stream_hub_delivery) and the applicable architecture checks. Run `npm run verify` before changing this decision or its implementation.
