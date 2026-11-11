<!-- [LAYER: UI] -->
# Operations Guide

This guide links the documented operational controls. It does not assert that the current repository is deployed as a production service.

## Routine checks

- Run `npm run verify` before merging code or documentation policy changes.
- Inspect `node bin/joy-check.mjs . --doctor` when architecture advisories or hotspots need diagnosis.
- Use `node bin/joy-trinity.mjs doctor` to inspect the portable queue/database/swarm state directory; use `selftest` to check the local primitives.
- Keep run status, provider outcome, ledger state, and persisted result consistent before marking recovery complete.

## Incident response

| Signal | Procedure |
|---|---|
| A run remains `UNKNOWN` or stalled | [Reconcile unknown and stalled runs](playbooks/PB-001-reconciling-unknown-and-stalled-runs.md) |
| Credential compromise or rotation | [Credential rotation and revocation](playbooks/PB-002-shard-credential-rotation-and-emergency-revocation.md) |
| Provider `429` or capacity `503` | [Rate limits and pool exhaustion](playbooks/PB-003-handling-provider-rate-limits-and-pool-exhaustion.md) |
| Pending transactional outbox entries | [Outbox and queue recovery](playbooks/PB-004-flushing-transactional-outbox-and-queue-recovery.md) |
| Zone validation, lock recovery, or cache pressure | [Joyzoning and JoyRide operations](playbooks/PB-005-joy-zoning-audit-and-joyride-cache-operations.md) |

## Recovery safety

Never blindly re-enqueue an ambiguous provider request. Preserve the run ID, attempt ID, tenant boundary, ledger history, event sequence, and source evidence. Record deviations in a post-mortem and add regression coverage before closing the incident.
