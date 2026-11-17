<!-- [LAYER: UI] -->

# ADR-0005: `UNKNOWN` Run State & No Unsafe Retry on Upstream Timeout

- **Status**: Accepted
- **Date**: 2026-11-07
- **Implementation**: [`src/domain/run/mod.rs`](../../src/domain/run/mod.rs), [`src/execution.rs`](../../src/execution.rs)

---

## Status

Accepted. Revisit this decision if its stated constraints or assumptions change.

**Implementation boundary:** The provider registry returns generated responses and injected faults; it does not call a live provider. `UNKNOWN` behavior is verified for the local state machine and is not evidence about a provider's billing, request acceptance, or webhook reconciliation behavior.

## Context

If a future live provider adapter times out after transmitting a request, or a worker crashes while `status == RunStatus::Streaming`, the outcome can be uncertain:
- Did the provider drop the request before billing, or did the provider accept the request and continue generating tokens that will be billed to the customer's API key?

If the execution plane treats a post-transmission timeout like a retryable network error and re-enqueues the run onto `DispatchQueue`, the customer can be billed **multiple times** for a single expensive reasoning prompt.

---

## Decision

Inherited from GALXAI's execution-authority philosophy:

1. **First-Class `RunStatus::Unknown` & `RunStatus::Reconciling` States**:
   - If `providers.execute` returns `FabricError::ProviderError { timeout: true, .. }`, [`HeavensFabric::execute_queued_run`](../../src/execution.rs#L373-L383) releases the shard concurrency lease in `PoolCoordinatorDO` and transitions the run to **`RunStatus::Unknown`**.
   - It **never** re-enqueues the run onto `DispatchQueue`.
   - Any subsequent attempt to call `execute_queued_run` on an `UNKNOWN` run is rejected by `D1Ledger::claim_execution` with `FabricError::DuplicateExecutionClaim`.
2. **Runner Crash Recovery (`recover_stalled_runs`)**:
   - When [`HeavensFabric::recover_stalled_runs`](../../src/execution.rs#L497-L580) inspects non-terminal runs after a restart:
     - Runs in `Reserved` or `Dispatched` with `attempt_id.is_none()` (never claimed by any runner) are safely re-enqueued.
     - Runs that were already claimed (`attempt_id.is_some()` or `status == RunStatus::Streaming`) check R2 first: if `result.json` was already written before the crash, the run is recovered and settled as `RunStatus::Succeeded`. Otherwise, its lease is released and it transitions to `RunStatus::Unknown`.
3. **Explicit Reconciliation (`reconcile_unknown_run`)**:
   - [`HeavensFabric::reconcile_unknown_run`](../../src/execution.rs#L583-L626) transitions `Unknown -> Reconciling`, and either settles the run as `Succeeded` (if a `NormalizedResult` was recovered from upstream logs/webhooks) or `Failed` (if confirmed unexecuted).

---

## Consequences

- **Positive**:
  - The local tests verify that injected ambiguous failures enter `UNKNOWN` without an automatic second modeled execution.
  - The modeled lease can be released so later local runs are not blocked by the unresolved run.
  - No guarantee about duplicate provider billing or cross-process recovery is established until a real provider and persistent infrastructure adapter are exercised.
- **Negative / Trade-offs**:
  - Runs that enter `UNKNOWN` require asynchronous reconciliation (`reconcile_unknown_run`) before reaching a terminal `SUCCEEDED` or `FAILED` state.

## Verification

The decision is covered by `cargo test` (test_10_11_provider_timeout_marks_unknown_and_reconciles_safely and test_16_runner_restart_recovery_and_live_stream_hub_delivery) and the applicable architecture checks. Run `npm run verify` before changing this decision or its implementation.
