<!-- [LAYER: CORE] -->

# Operational Playbooks & On-Call Runbooks

This directory contains actionable **Operational Playbooks (SOPs)** for operating, troubleshooting, and recovering the **HEAV3NS Federated Inference Fabric (`galxai`)**.

---

## Playbook Index

| Playbook ID | Title | Trigger Condition / Alert | Primary APIs & Methods |
| :--- | :--- | :--- | :--- |
| [**PB-001**](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-001-reconciling-unknown-and-stalled-runs.md) | Reconciling `UNKNOWN` & Stalled Execution Runs | Runs in `RunStatus::Unknown` or worker restart during active traffic | `recover_stalled_runs`, `reconcile_unknown_run`, `r2.load_result` |
| [**PB-002**](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-002-shard-credential-rotation-and-emergency-revocation.md) | Shard Credential Rotation & Emergency Revocation | Routine API key rotation, suspected key leak, or `422` expired evidence | `rotate_credential`, `revoke_shard`, `update_model_evidence` |
| [**PB-003**](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-003-handling-provider-rate-limits-and-pool-exhaustion.md) | Handling Provider Rate Limits (`429`) & Pool Exhaustion (`503`) | Spike in `429 Too Many Requests` or `503 no_available_capacity` | `report_shard_rate_limit`, `sweep_expired_leases`, `POST /v1/shards` |
| [**PB-004**](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-004-flushing-transactional-outbox-and-queue-recovery.md) | Flushing the Transactional Outbox & Dispatch Queue Recovery | Runs remaining in `RESERVED` or `pending_outbox_entries() > 0` | `pending_outbox_entries`, `flush_pending_outbox`, `process_next_queue_item` |
| [**PB-005**](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-005-joy-zoning-audit-and-joyride-cache-operations.md) | Joy-Zoning v10 Architectural Audit & JoyRide Cache Operations | CI layer violation, `poison_recovery_count > 0`, or cache memory pressure | `validate_joy_zoning`, `SharedState::poison_recovery_count`, `JoyRideBudgetConfig` |

---

## Incident Severity & Escalation Matrix

| Severity | Definition | Target Response | Applicable Playbooks |
| :---: | :--- | :---: | :--- |
| **SEV-1** | Compromised customer API key, cross-tenant boundary alert, or runner fleet restart leaving runs in `UNKNOWN` | **Immediate (< 5 min)** | [PB-001](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-001-reconciling-unknown-and-stalled-runs.md), [PB-002](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-002-shard-credential-rotation-and-emergency-revocation.md) |
| **SEV-2** | Pool capacity exhaustion (`503`), upstream provider 429 storm, or stalled outbox entries | **< 15 min** | [PB-003](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-003-handling-provider-rate-limits-and-pool-exhaustion.md), [PB-004](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-004-flushing-transactional-outbox-and-queue-recovery.md) |
| **SEV-3** | Expired `ModelEvidence` (`422`), Joy-Zoning lint failure, or JoyRide cache pressure trim | **< 1 hour** | [PB-002](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-002-shard-credential-rotation-and-emergency-revocation.md), [PB-005](file:///Users/bozoegg/Desktop/GALXAI/docs/playbooks/PB-005-joy-zoning-audit-and-joyride-cache-operations.md) |

