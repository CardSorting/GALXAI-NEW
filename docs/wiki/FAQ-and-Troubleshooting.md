<!-- [LAYER: UI] -->

# FAQ & Troubleshooting

> **Current-state boundary:** The answers below describe the local Rust implementation. Its ledger, queue, and `R2ObjectStore` are in-memory, and provider calls are simulated. Production persistence, live-provider billing, and deployed operations are not established.

## Frequently Asked Questions (FAQ)

### Q1: Can two tenants share a `Shard` or a `WorkloadPool` to pool rate limits?
**No.** By design, every `Shard` and `WorkloadPool` in `galxai` is strictly tenant-owned (`tenant_id`). Attempting to reference another tenant's shard when creating a pool, or colliding with an existing shard/pool ID across tenants, fails immediately with `FabricError::CrossTenantAccess` (`HTTP 403 Forbidden`).

### Q2: Can a single tenant share one `Shard` across multiple `WorkloadPool`s?
**Yes.** A tenant can register one `Shard` (e.g., `shard_a1_openai` with `max_concurrency: 4`) and include `"shard_a1_openai"` in `pool_reasoning`, `pool_fast`, and `pool_code`. Each pool applies its own `SelectionPolicy` and `max_pool_concurrency`, while the underlying `Shard` enforces its global `max_concurrency` across all active leases.

### Q3: What happens if a user closes their browser tab while a request is streaming?
While the process remains alive, execution is independent of the HTTP client connection and the user can replay stored event records or fetch the result. The current `R2ObjectStore` is a process-local map; process termination loses it, so this is not durable recovery across restart.

### Q4: Why does a provider timeout put the run into `UNKNOWN` instead of automatically retrying on another shard?
The local adapter can inject a timeout to test ambiguous-outcome handling. The model transitions the run to `RunStatus::Unknown`, releases the modeled lease, and does not automatically re-enqueue it. No live provider request or double-billing behavior is exercised. See [ADR-0005](../adr/ADR-0005-unknown-run-state-and-no-unsafe-retry-on-timeout.md) and [PB-001](../playbooks/PB-001-reconciling-unknown-and-stalled-runs.md).

### Q5: What is the difference between `422 Unprocessable Entity` and `503 Service Unavailable` on `POST /v1/runs`?
- **`422 Unprocessable Entity` (`unsupported_capability`)**: Permanent configuration mismatch—no shard in the candidate pool(s) has fresh (`is_fresh_at(now)`) `ModelEvidence` supporting the requested `model` and `required_capabilities`.
- **`503 Service Unavailable` (`no_available_capacity`)**: Transient load condition—at least one shard supports the requested `model` and capabilities, but all eligible shards are currently in rate-limit `Cooldown`, `Revoked`, or at `max_concurrency`.

### Q6: Does Selective GALX always beat Direct or Full GALX?
No. In the Commission 13 saturation sweep, Direct passed 69 of 175 all-gate points, Selective 61, JoyRide plus single-flight 57, and Full GALX 44. Selective matched Full's 79 completions at half the modeled GALX cost in one provider-limited comparison, but Selective lost to Full on some workloads and that central case failed latency, failure/deadline, and utilization gates. See [KB-06](../knowledgebase/06-execution-strategies-and-candidate-study.md).

### Q7: Are the 7-to-39 competing completions a production throughput claim?
No. They are completions in a matched synthetic provider-limited simulation: cold-unique competitors completed 7/40 under Direct and 39/40 under Selective. It demonstrates modeled capacity reassignment under the configured bottleneck, not a real provider quota or production throughput multiplier.

---

## Troubleshooting Matrix

| Symptom / Error | Root Cause | Resolution |
| :--- | :--- | :--- |
| `422 unsupported_capability` on a model that was registered | `ModelEvidence.expires_at` is in the past, or `required_capabilities` includes a capability not listed on the shard's `ModelEvidence`. | Call `ShardRegistry::update_model_evidence` with a refreshed `verified_at` and `expires_at` (see [PB-002](../playbooks/PB-002-shard-credential-rotation-and-emergency-revocation.md)). |
| `503 no_available_capacity` when no runs appear active | A shard is in 60s rate-limit `Cooldown`, was `Revoked`, or a runner crashed without releasing a `Lease`. | Inspect shard `availability` and `cooldown_until` via `GET /v1/shards`; run `recover_stalled_runs()` or `PoolCoordinatorDO::sweep_expired_leases` (see [PB-003](../playbooks/PB-003-handling-provider-rate-limits-and-pool-exhaustion.md)). |
| Run stuck in `RESERVED` state | Worker crashed between `commit_reservation_and_outbox` and `mark_outbox_dispatched`. | Call `fabric.flush_pending_outbox()` or `fabric.recover_stalled_runs()` (see [PB-004](../playbooks/PB-004-flushing-transactional-outbox-and-queue-recovery.md)). |
| Run in `UNKNOWN` state | Upstream provider timeout or runner restart during `STREAMING`. | Follow [PB-001: Reconciling `UNKNOWN` and Stalled Execution Runs](../playbooks/PB-001-reconciling-unknown-and-stalled-runs.md). |
| `500 encryption_error` on shard decryption | `master_secret` changed across restarts, or cross-tenant/tampered ciphertext was passed. | Verify platform `master_secret` matches the secret used at registration, or rotate the shard credential via `rotate_credential`. |

