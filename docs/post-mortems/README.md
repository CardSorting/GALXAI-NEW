<!-- [LAYER: CORE] -->

# Incident Post-Mortems

This directory contains blameless engineering **Post-Mortems** for the **HEAV3NS Federated Inference Fabric (`galxai`)**. Each post-mortem documents a real or fault-injected architectural failure mode, its root cause, customer/system impact, and the exact code-level mitigation and regression test added to [`tests/acceptance.rs`](file:///Users/bozoegg/Desktop/GALXAI/tests/acceptance.rs).

---

## Post-Mortem Registry

| ID | Incident Title | Severity | Root Cause | Permanent Code Mitigation & Regression Test |
| :--- | :--- | :---: | :--- | :--- |
| [**PM-001**](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/PM-001-duplicate-paid-inference-on-upstream-timeout.md) | Duplicate Paid Inference on Upstream Provider Gateway Timeout | **SEV-1** | Treating post-transmission upstream timeouts as queue-retryable errors | `RunStatus::Unknown`, `reconcile_unknown_run`, `claim_execution` guard (`test_10_11_provider_timeout_marks_unknown_and_reconciles_safely`) |
| [**PM-002**](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/PM-002-lost-runs-between-ledger-commit-and-queue-dispatch.md) | Orphaned `RESERVED` Runs Between Ledger Commit & Queue Dispatch | **SEV-1** | Non-atomic gap between `D1Ledger` reservation write and `DispatchQueue::enqueue` | Transactional outbox (`commit_reservation_and_outbox`, `mark_outbox_dispatched`, `flush_pending_outbox`) (`test_16_runner_restart_recovery_and_live_stream_hub_delivery`) |
| [**PM-003**](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/PM-003-aes-gcm-deterministic-nonce-reuse-on-same-revision.md) | `AES-256-GCM` Nonce Reuse Risk on Same-Revision Credential Encryption | **SEV-1 (Security)** | Deriving 96-bit GCM nonces solely from deterministic `(tenant_id, shard_id, revision)` | `Uuid::new_v4()` CSPRNG entropy mixed into `generate_nonce` + AEAD `AAD` (`test_15_edge_cases_validation_revocation_rotation_and_outbox_recovery`) |
| [**PM-004**](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/PM-004-leaked-shard-leases-and-rwlock-poison-cascade.md) | Leaked Shard Concurrency Leases on Worker Crash & RwLock Poison Cascade | **SEV-2** | Crashed runners leaving `active_leases` permanently occupied; raw `.unwrap()` on `RwLock` | `sweep_expired_leases`, `recover_stalled_runs` lease cleanup, `SharedState<T>` poison recovery (`test_15` & `test_16`) |
| [**PM-005**](file:///Users/bozoegg/Desktop/GALXAI/docs/post-mortems/PM-005-stale-capability-admission-and-rate-limit-thrashing.md) | Stale Model Capability Admission & HTTP 429 Rate-Limit Thrashing | **SEV-2** | Routing to expired model evidence and re-selecting 429-throttled shards on subsequent runs | `ModelEvidence::is_fresh_at(now)` check + `report_shard_rate_limit` automatic shard/pool cooldown (`test_04` & `test_05`) |

---

## Blameless Post-Mortem Standards

1. **Every SEV-1/SEV-2 incident must produce a deterministic acceptance test** in [`tests/acceptance.rs`](file:///Users/bozoegg/Desktop/GALXAI/tests/acceptance.rs) that reproduces the exact fault condition (via `SimulatedFault` or state injection) and verifies the fix.
2. **Every operational recovery procedure** discovered during an incident must be codified in [`docs/playbooks/`](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/README.md).

