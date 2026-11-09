<!-- [LAYER: CORE] -->

# FAQ & Troubleshooting

## Frequently Asked Questions (FAQ)

### Q1: Can two tenants share a `Shard` or a `WorkloadPool` to pool rate limits?
**No.** By design, every `Shard` and `WorkloadPool` in `galxai` is strictly tenant-owned (`tenant_id`). Attempting to reference another tenant's shard when creating a pool, or colliding with an existing shard/pool ID across tenants, fails immediately with `FabricError::CrossTenantAccess` (`HTTP 403 Forbidden`).

### Q2: Can a single tenant share one `Shard` across multiple `WorkloadPool`s?
**Yes.** A tenant can register one `Shard` (e.g., `shard_a1_openai` with `max_concurrency: 4`) and include `"shard_a1_openai"` in `pool_reasoning`, `pool_fast`, and `pool_code`. Each pool applies its own `SelectionPolicy` and `max_pool_concurrency`, while the underlying `Shard` enforces its global `max_concurrency` across all active leases.

### Q3: What happens if a user closes their browser tab while a slow reasoning model is streaming?
Nothing is lost. The runner worker executes independently of any HTTP client connection, writing every `RunEvent` segment (`000001.json`, `000002.json`, ...) and the final `result.json` + `manifest.json` to `R2ObjectStore`. When the user returns, they can either replay missed SSE events via `GET /v1/runs/:run_id/events` with `Last-Event-ID` or fetch the completed response via `GET /v1/runs/:run_id/result`.

### Q4: Why does a provider timeout put the run into `UNKNOWN` instead of automatically retrying on another shard?
If a timeout occurs **after** the HTTP request payload was transmitted to OpenAI/Anthropic/Google, the upstream provider may still complete the generation and bill the customer's API key. Automatically re-submitting the prompt to a second shard would double-bill the customer. Instead, `galxai` transitions the run to `RunStatus::Unknown`, releases the shard concurrency lease, and waits for `reconcile_unknown_run` (see [ADR-0005](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0005-unknown-run-state-and-no-unsafe-retry-on-timeout.md) and [PB-001](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-001-reconciling-unknown-and-stalled-runs.md)).

### Q5: What is the difference between `422 Unprocessable Entity` and `503 Service Unavailable` on `POST /v1/runs`?
- **`422 Unprocessable Entity` (`unsupported_capability`)**: Permanent configuration mismatch—no shard in the candidate pool(s) has fresh (`is_fresh_at(now)`) `ModelEvidence` supporting the requested `model` and `required_capabilities`.
- **`503 Service Unavailable` (`no_available_capacity`)**: Transient load condition—at least one shard supports the requested `model` and capabilities, but all eligible shards are currently in rate-limit `Cooldown`, `Revoked`, or at `max_concurrency`.

---

## Troubleshooting Matrix

| Symptom / Error | Root Cause | Resolution |
| :--- | :--- | :--- |
| `422 unsupported_capability` on a model that was registered | `ModelEvidence.expires_at` is in the past, or `required_capabilities` includes a capability not listed on the shard's `ModelEvidence`. | Call `ShardRegistry::update_model_evidence` with a refreshed `verified_at` and `expires_at` (see [PB-002](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-002-shard-credential-rotation-and-emergency-revocation.md)). |
| `503 no_available_capacity` when no runs appear active | A shard is in 60s rate-limit `Cooldown`, was `Revoked`, or a runner crashed without releasing a `Lease`. | Inspect shard `availability` and `cooldown_until` via `GET /v1/shards`; run `recover_stalled_runs()` or `PoolCoordinatorDO::sweep_expired_leases` (see [PB-003](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-003-handling-provider-rate-limits-and-pool-exhaustion.md)). |
| Run stuck in `RESERVED` state | Worker crashed between `commit_reservation_and_outbox` and `mark_outbox_dispatched`. | Call `fabric.flush_pending_outbox()` or `fabric.recover_stalled_runs()` (see [PB-004](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-004-flushing-transactional-outbox-and-queue-recovery.md)). |
| Run in `UNKNOWN` state | Upstream provider timeout or runner restart during `STREAMING`. | Follow [PB-001: Reconciling `UNKNOWN` and Stalled Execution Runs](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-001-reconciling-unknown-and-stalled-runs.md). |
| `500 encryption_error` on shard decryption | `master_secret` changed across restarts, or cross-tenant/tampered ciphertext was passed. | Verify platform `master_secret` matches the secret used at registration, or rotate the shard credential via `rotate_credential`. |

