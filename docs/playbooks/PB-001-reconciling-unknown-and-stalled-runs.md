<!-- [LAYER: UI] -->

# PB-001: Reconciling `UNKNOWN` and Stalled Execution Runs

- **Playbook ID**: PB-001
- **Related ADR / Post-Mortem**: [ADR-0005](../adr/ADR-0005-unknown-run-state-and-no-unsafe-retry-on-timeout.md), [PM-001](../post-mortems/PM-001-duplicate-paid-inference-on-upstream-timeout.md)
- **Target Audience**: On-Call SRE / Platform Engineering

---

## Triage at a glance

| Signal | Required safety invariant |
|---|---|
| An execution is `UNKNOWN`, or a claimed run is found after a worker restart. | Never re-enqueue an ambiguous provider request until non-execution is confirmed. |

## Remediation steps

Follow the ordered procedure in this playbook. Record the affected tenant and run identifiers, inspect persisted evidence before mutation, and stop if the provider outcome or ownership boundary is ambiguous.

## 1. When to Use This Playbook

Execute this playbook when:
1. A runner worker instance crashes or restarts during active traffic.
2. An upstream inference provider (`OpenAI`, `Anthropic`, `Google`) experiences a gateway timeout after request transmission, causing one or more runs to enter `RunStatus::Unknown`.

> **CRITICAL RULE**: Never manually re-enqueue an `UNKNOWN` run onto `DispatchQueue` without first confirming that the upstream provider did not accept and bill the original request.

---

## 2. Step-by-Step Recovery after Runner Restart (`recover_stalled_runs`)

When a runner restarts, invoke [`HeavensFabric::recover_stalled_runs`](../../src/execution.rs#L497-L580):

```rust
let recovered_runs = fabric.recover_stalled_runs()?;
for run in &recovered_runs {
    println!(
        "Recovered run_id={} tenant={} status={:?} attempt={:?}",
        run.run_id, run.tenant_id, run.status, run.attempt_id
    );
}
```

### What `recover_stalled_runs()` Automatically Performs
1. **Flushes Transactional Outbox**: Calls `fabric.flush_pending_outbox()` to enqueue any runs committed in `RESERVED` state whose outbox entry had not yet been dispatched.
2. **Re-queues Unclaimed Runs (`attempt_id.is_none()`)**: Any run in `Reserved` or `Dispatched` that was never claimed by a runner worker is transitioned to `Dispatched` and re-enqueued onto `DispatchQueue`.
3. **Auto-Settles Runs with Persisted R2 Results**: For runs that were claimed (`Streaming`) before the crash, it checks `fabric.r2.load_result(&run.tenant_id, &run.run_id)`:
   - If `result.json` already exists in R2, it generates `manifest.json`, commits `RunStatus::Succeeded` and usage attribution in `D1Ledger`, releases the pool lease, and closes the `StreamHubDO` channel.
4. **Isolates Ambiguous In-Flight Runs as `UNKNOWN`**: If `result.json` does not exist in R2 for a claimed run, it releases the pool lease in `PoolCoordinatorDO` and transitions the run to `RunStatus::Unknown`.

---

## 3. Step-by-Step Reconciliation of `UNKNOWN` Runs (`reconcile_unknown_run`)

For each run in `RunStatus::Unknown`:

### Step 1: Inspect the Run & Partial R2 Event Segments
```rust
let run = fabric.ledger.get_run_for_tenant(tenant_id, run_id)?;
assert_eq!(run.status, galxai::domain::RunStatus::Unknown);

let partial_events = fabric.replay_events(tenant_id, run_id, None)?;
println!("Partial event segments in R2: {}", partial_events.len());
```

### Step 2A: If Upstream Completed (Result Recovered)
If upstream provider logs or webhooks provide the completed output and token usage, construct a `NormalizedResult` and settle the run as `SUCCEEDED`:

```rust
use chrono::Utc;
use galxai::domain::{NormalizedResult, UsageRecord};

let settled = fabric.reconcile_unknown_run(
    tenant_id,
    run_id,
    Some(NormalizedResult {
        run_id: run.run_id.clone(),
        tenant_id: tenant_id.to_string(),
        provider: run.provider.unwrap(),
        model: run.model.clone(),
        shard_id: run.shard_id.clone().unwrap(),
        output_text: recovered_text,
        tool_calls: vec![],
        usage: UsageRecord {
            prompt_tokens,
            completion_tokens,
            total_tokens: prompt_tokens + completion_tokens,
        },
        completed_at: Utc::now(),
    }),
)?;
assert_eq!(settled.status, galxai::domain::RunStatus::Succeeded);
```

### Step 2B: If Upstream Confirmed Non-Execution
If upstream logs confirm the request was dropped before billing, pass `None` to transition `Unknown -> Reconciling -> Failed`:

```rust
let failed = fabric.reconcile_unknown_run(tenant_id, run_id, None)?;
assert_eq!(failed.status, galxai::domain::RunStatus::Failed);
```
Once marked `FAILED`, the tenant can safely submit a new run with a new `Idempotency-Key`.

## Verification

Confirm the original symptom is absent, state and leases are consistent, and no unsafe provider attempt was added. Regression coverage: `test_10_11_provider_timeout_marks_unknown_and_reconciles_safely and test_16_runner_restart_recovery_and_live_stream_hub_delivery` in [`tests/acceptance.rs`](../../tests/acceptance.rs).
