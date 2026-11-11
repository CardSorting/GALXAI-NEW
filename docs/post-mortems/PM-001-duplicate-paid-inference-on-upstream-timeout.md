<!-- [LAYER: UI] -->

# PM-001: Duplicate Paid Inference on Upstream Provider Gateway Timeout

- **Incident ID**: PM-001
- **Severity**: SEV-1 (Customer Financial & Execution Authority Impact)
- **Status**: Resolved & Verified by Automated Regression Test
- **Related ADR**: [ADR-0005](../adr/ADR-0005-unknown-run-state-and-no-unsafe-retry-on-timeout.md)
- **Related Playbook**: [PB-001](../playbooks/PB-001-reconciling-unknown-and-stalled-runs.md)

---

## Summary

During fault-injection testing of long-running reasoning workloads (`claude-3-7-sonnet`), an upstream gateway timeout (`SimulatedFault::Timeout`) occurred **after** the HTTP request payload had been transmitted to the provider. In early queue-worker designs that rely on automatic queue retry on worker error, a post-transmission timeout caused the queue consumer to re-deliver the run and invoke the provider a second time—resulting in **duplicate paid inference billing** on the customer's BYOK API key.

---

## 2. Timeline & Fault Sequence

1. **`T+00s`**: Tenant `tenant_A` submits `POST /v1/runs` for `claude-3-7-sonnet` (`Capability::Reasoning`).
2. **`T+01s`**: `PoolCoordinatorDO` reserves `lease_id` on `shard_a1` and dispatches `run_id` to `DispatchQueue`.
3. **`T+02s`**: Runner worker claims execution (`status = STREAMING`, `attempt_id = att_...`), decrypts `shard_a1`'s API key, emits `run.started`, and dispatches the HTTP request to the provider.
4. **`T+30s`**: Upstream connection times out (`ProviderError { timeout: true, .. }`) before the final response frame is received, even though the upstream provider accepted the prompt and billed the tokens.
5. **The Hazard**: If the runner leaves the run retryable or re-enqueues `run_id`, a second runner invocation will submit the exact same prompt to the provider again.

---

## Root cause

A timeout after request transmission is **not** a clean negative acknowledgment (`NACK`). The external provider is an independent state machine that may have already committed and billed the execution. Treating an ambiguous post-transmission timeout identically to a pre-transmission admission failure violates GALXAI's **Execution Authority** invariant.

---

## 4. Engineering Resolution

1. **Transition to `RunStatus::Unknown` on Timeout**:
   - In [`HeavensFabric::execute_queued_run`](../../src/execution.rs#L373-L383), when `FabricError::ProviderError { timeout: true, .. }` is caught:
     - The shard concurrency lease is immediately released via `coord.release_lease(tenant_id, &lease_id)`.
     - The run status transitions `Streaming -> Unknown` with error context `"provider timeout (awaiting reconciliation): ..."`.
     - The run is **not** re-enqueued to `DispatchQueue`.
2. **Block Re-Execution of `UNKNOWN` Runs**:
   - [`D1Ledger::claim_execution`](../../src/ledger.rs#L334-L338) rejects any execution claim where `run.attempt_id.is_some() || run.status != RunStatus::Dispatched` with `FabricError::DuplicateExecutionClaim`.
3. **Crash Recovery Inspection (`recover_stalled_runs`)**:
   - In [`HeavensFabric::recover_stalled_runs`](../../src/execution.rs#L527-L574), if a runner crashes while a run is `STREAMING`:
     - It checks `R2ObjectStore::load_result(tenant_id, run_id)`. If `result.json` was written right before the crash, it settles the run as `SUCCEEDED`.
     - Otherwise, it transitions the run to `RunStatus::Unknown` and releases its lease without re-queuing.
4. **Explicit Reconciliation Workflow (`reconcile_unknown_run`)**:
   - Added [`HeavensFabric::reconcile_unknown_run`](../../src/execution.rs#L583-L626) (`Unknown -> Reconciling -> Succeeded | Failed`).

---

## Action items

- [x] Keep ambiguous provider timeouts in `UNKNOWN`; never blindly retry. Preserve reconciliation and no-duplicate-claim regression coverage.
- [ ] Validate the relevant invariant with production telemetry before describing it as a production outcome. Current repository evidence is test or simulation evidence.

## Lessons learned

- A timeout after transmission is not proof of provider non-execution. Execution authority must be explicit and auditable.
- Keep incident records linked to an operator procedure and regression evidence.

## 5. Verification

- Verified by [`test_10_11_provider_timeout_marks_unknown_and_reconciles_safely`](../../tests/acceptance.rs#L716-L824) and [`test_16_runner_restart_recovery_and_live_stream_hub_delivery`](../../tests/acceptance.rs#L1279-L1469).

