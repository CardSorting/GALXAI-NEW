<!-- [LAYER: UI] -->
# ADR-0009: Three-Boundary Tenant, Application & Installation Isolation

- **Status**: Accepted
- **Date**: 2026-11-17
- **Deciders**: GALXAI Core Architecture & Security Maintainers
- **Related work**: [Commission 19 Isolation Report](../COMMISSION-19-ISOLATION-REPORT.md), [KB-11](../knowledgebase/11-tenant-application-isolation-and-fault-domains.md), [PB-006](../playbooks/PB-006-tenant-application-quarantine-and-recovery.md)

## Status

Accepted and implemented across Rust `DOMAIN`, `CORE`, `INFRASTRUCTURE`, `UI`, Cloudflare Worker (`cloudflare/`), and Studio (`frontend/`), while preserving full backward compatibility with legacy unscoped tenant bearer tokens and `federated-inference` workflows.

## Context

Prior hardening established strong `tenant_id` credential encryption and route-level ownership checks, but exposed four structural classes of boundary coupling:
1. No explicit runtime representation separated a **Tenant**, an **Application**, and a **Tenant-Application installation**, forcing application/feature failures and tenant quota/lifecycle states to share coarse controls.
2. Cache keys (`JoyRide`), Single-Flight coalescing, `Idempotency-Key` indexes, dispatch queueing, efficiency metrics, and CMS SSE/Ops/Edge Caches omitted application/installation boundaries or relied on implicit `app_id`/slug conventions that collided under adversarial multi-tenant inputs.
3. Unhandled errors or corrupt R2 state in CMS Ops/Chat/Analytics could silently reset production site state or abort shared cron sweeps across unrelated tenants.
4. Suspended or quarantined tenants remained transiently accepted via cached KV principals at the Cloudflare Edge, and ambiguous/failed queue executions risked infinite retry loops.

## Decision

Adopt an explicit **Three-Boundary Isolation Model** rooted at `tenant_id` (`Tenant` -> `Application` -> `TenantApplication`), mediated via the formal [`IIsolationRegistry`](../../src/domain/interfaces/isolation.rs) trait in `DOMAIN` and [`IsolationStore`](../../src/infrastructure/isolation_store.rs) in `INFRASTRUCTURE`:

1. Keep `tenant_id` as the sovereign root ownership/cryptographic boundary; add `ApplicationDefinition` and `TenantApplicationInstallation` aggregates with deterministic 12-stage lifecycle transitions and monotonic `generation_epoch` fencing.
2. Scope `ExecutionRun`, `QueueMessage`, `PlatformApiTokenRecord`, `JoyRideEngine`, `SingleFlightCoordinator`, and `Idempotency-Key` attribution across `(tenant_id, application_id, tenant_application_id)` while preserving legacy unscoped defaults (`federated-inference`) for backward compatibility.
3. Enforce fair per-tenant round-robin scheduling, bounded MPSC/broadcast buffers, tenant CAS storage quotas, auto-quarantine on repeated installation failures, shared-dependency circuit breakers, fail-closed CMS state/ownership guards, and edge D1/KV/Queue/email containment.

### Options considered

- **Option A — Separate OS process per tenant-application**: Rejected for this single-binary Cloudflare Container architecture due to memory/cold-start overhead and loss of shared-nothing in-process scheduling ergonomics.
- **Option B — Ad-hoc boolean flags on `ExecutionRun` without a domain lifecycle FSM or epoch fencing**: Rejected because asynchronous queue retries and stalled workers cannot safely distinguish pre-quarantine from post-recovery work without monotonic generation epochs.

## Consequences

### Positive

- Faults in a single Tenant-Application installation automatically quarantine and fence only that installation without degrading healthy installations or sibling tenants.
- Cross-tenant, cross-application, and cross-installation cache, Single-Flight, idempotency, SSE, CAS, quota, and Edge order/session leakage paths fail closed with attributed audit telemetry (`IsolationAttributionEvent`).
- Strict Joy-Zoning (`DOMAIN` 0% I/O, `IIsolationRegistry` contractual sovereignty, `SharedState<T>` poison resilience) and `<800`-line module caps remain intact (`Grade A+`).

### Negative / trade-offs

- Adds boundary resolution and lease acquisition checks on submission and worker dispatch paths (in-memory O(1)/O(N_installations) lookup).
- Existing callers without explicit `application_id`/`tenant_application_id` default to `"federated-inference"` unless pinned on bearer tokens.

## Verification

- Verified via [`tests/c19_suite.rs`](../../tests/c19_suite.rs) ([`boundary_and_data_isolation.rs`](../../tests/c19_mods/boundary_and_data_isolation.rs), [`fault_containment_and_lifecycle.rs`](../../tests/c19_mods/fault_containment_and_lifecycle.rs)), [`cloudflare/tests/worker-c19-isolation.test.mjs`](../../cloudflare/tests/worker-c19-isolation.test.mjs), [`frontend/tests/c19-workspace-isolation.test.ts`](../../frontend/tests/c19-workspace-isolation.test.ts), `npm run verify`, `npm run verify:worker`, `npm run verify:frontend`, and `npm run verify:press`.
