<!-- [LAYER: UI] -->

# PB-006: Tenant-Application Quarantine, Circuit Breaker & Boundary Recovery

- **Playbook ID**: PB-006
- **Related ADR / KB**: [ADR-0009](../adr/ADR-0009-three-boundary-tenant-application-isolation.md), [KB-11](../knowledgebase/11-tenant-application-isolation-and-fault-domains.md), [Commission 19 Isolation Report](../COMMISSION-19-ISOLATION-REPORT.md)
- **Target Audience**: Core Platform Operators & Security Incident Responders

---

## Triage at a glance

| Signal | Boundary | Required safety invariant |
|---|---|---|
| HTTP `503 boundary_unavailable`, installation `lifecycle_state: "quarantined"` | **Tenant-Application** | Never clear quarantine before inspecting failure attribution events and ensuring stale queue work at the superseded `generation_epoch` was fenced. |
| Repeated `503` on all tenants for a single `application_id` | **Application** | Suspend or mark the defective application `Degraded` rather than altering unrelated applications or customer tenants. |
| `403 cross_tenant_forbidden` / `cross_application_forbidden` surge or noisy-neighbor `429 quota_exceeded` | **Tenant** | Restrict or suspend the offending tenant via `/v1/isolation/tenants/:tenant_id/status` (internal secret required for cross-tenant admin action) without disturbing innocent tenants. |
| `SharedDependencyUnavailable` across unrelated tenants/apps | **Shared Dependency** | Inspect `/v1/isolation/dependencies` circuit states and avoid retry storms while upstream recovery proceeds. |

---

## Remediation steps

1. **Inspect health and attribution telemetry**:
   - Query tenant health: `GET /v1/isolation/tenant/health`
   - Query installation health & `generation_epoch`: `GET /v1/isolation/installations/:inst_id/health`
   - Query attributed isolation/failure events: `GET /v1/isolation/events?application_id=...&tenant_application_id=...`
2. **Isolate the failing boundary without expanding blast radius**:
   - **Single installation runaway/collapse**: Call `POST /v1/isolation/installations/:inst_id/lifecycle` with `{"action":"quarantine","reason":"<incident-id>"}` (auto-quarantine also triggers automatically after `quarantine_failure_threshold` consecutive failures). Verify `fenced: true` so queued jobs and cached/inflight work are evicted.
   - **Shared application regression**: Call `PUT /v1/isolation/applications/:app_id/status` (with `x-galxai-internal-secret` for platform apps) setting `{"status":"suspended","reason":"<incident-id>"}`.
   - **Abusive or compromised tenant**: Call `PUT /v1/isolation/tenants/:tenant_id/status` with `{"status":"suspended","reason":"<incident-id>"}` (plus `x-galxai-internal-secret` from operator tooling). Edge KV bearer caches invalidate immediately on the next request.
3. **Recover cleanly with monotonic epoch protection**:
   - Apply configuration fix (`PUT /v1/isolation/installations/:inst_id/config`) or rollback/upgrade (`{"action":"rollback"}` / `{"action":"upgrade","target_version":"..."}`) via `POST /v1/isolation/installations/:inst_id/lifecycle`.
   - Trigger recovery: `POST /v1/isolation/installations/:inst_id/lifecycle` with `{"action":"recover"}` followed by `{"action":"activate"}` (which increments `generation_epoch` cleanly and rejects any leftover queued jobs stamped with older epochs).
   - For shared dependencies tripped via maintenance/outage, inspect `GET /v1/isolation/dependencies` and restore with `POST /internal/isolation/dependencies/:dep/circuit` (`{"action":"reset"}`) using `x-galxai-internal-secret`.

---

## Verification

- Confirm installation returns `lifecycle_state: "active"` and `recovery_status: "recovered"` on `GET /v1/isolation/installations/:inst_id/health`.
- Confirm zero new `IsolationViolation` or `SharedDependencyUnavailable` events appear in `GET /v1/isolation/events`.
- Re-run `cargo test --test c19_suite` and `npm run verify`.
