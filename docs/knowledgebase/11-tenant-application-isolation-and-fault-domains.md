<!-- [LAYER: UI] -->

# KB-11: Three-Boundary Tenant, Application & Installation Isolation

> **Implementation boundary:** This article documents the multi-boundary isolation, fault-containment, resource governance, and 12-stage lifecycle state machine implemented in the local Rust control plane/runtime and companion Cloudflare Worker & Studio packages.

## 1. Three Explicit Isolation Boundaries

GALXAI enforces three distinct, non-interchangeable isolation boundaries ([`src/domain/isolation/`](../../src/domain/isolation/mod.rs), [`src/infrastructure/isolation_store.rs`](../../src/infrastructure/isolation_store.rs), [`src/core/isolation_guard.rs`](../../src/core/isolation_guard.rs)):

1. **Tenant Boundary (`tenant_id`)**: Root security, credential (`AesGcmVault` key + AAD), ledger (`D1Ledger`), object storage (`R2ObjectStore`), tier quota, and data-ownership boundary. Cross-tenant access attempts fail closed with `403 cross_tenant_forbidden` (or indistinguishable `404` on CAS/storefront order tracking) and emit a `FailureClassification::IsolationViolation` attribution event.
2. **Application Boundary (`application_id`)**: Separates shared runtime workloads (`federated-inference`, `heav3ns-press-cms`, `cms-commerce-ops`, `cms-live-chat`, `cms-analytics`, `cms-email`) and tenant-owned applications (`ApplicationOwnerScope::TenantOwned`). Controls application lifecycle (`Active`, `Degraded`, `Suspended`, `Retired`), capability/provider requirements, shared dependency health, global concurrency ceilings, and application-level circuit breaking.
3. **Tenant-Application Boundary (`tenant_application_id`)**: Represents a specific installation of an application inside a tenant (`TenantApplicationInstallation`), with independent configuration, pool confinement (`allowed_pool_ids`), per-installation concurrency/daily budgets, linked CMS site bindings, health telemetry, and an independent **monotonic `generation_epoch`** fencing token.

---

## 2. Five-Tier Fault & Failure-Domain Containment

Failures are contained at the narrowest responsible tier:

1. **Tier 1 — Tenant-Application Installation Collapse (Scenario A)**: Repeated installation runtime failures increment `consecutive_failures` toward `quarantine_failure_threshold`. Reaching the threshold transitions ONLY that installation to `InstallationLifecycleState::Quarantined`, increments `generation_epoch`, and invokes [`HeavensFabric::fence_boundary_resources`](../../src/core/isolation_guard.rs) to purge its queued runs, evict its JoyRide entries, abort its SingleFlight waiters, and reject in-flight stale work. Sibling installations of the same app and sibling applications in the same tenant remain healthy.
2. **Tier 2 — Application-Level Degradation / Failure (Scenario B)**: Transitioning `ApplicationLifecycleStatus` to `Suspended` or `Retired` (or opening its application circuit) rejects new admissions and queued worker claims for that application with `503 boundary_unavailable` while leaving unrelated applications operational.
3. **Tier 3 — Tenant Noisy-Neighbor / Runaway Execution (Scenario C)**: Enforces per-tenant concurrency limits, per-tenant queue depth caps (`TenantResourceLimits::for_tier`), CAS/R2 tenant storage byte caps, and fair round-robin scheduling in [`DispatchQueue`](../../src/core/stream_queue.rs) so one flooding tenant cannot starve or evict other tenants.
4. **Tier 4 — Shared Infrastructure Dependency Failure (Scenario D)**: Tracks per-dependency circuit breakers (`SharedDependencyKind`: `D1Ledger`, `R2ObjectStore`, `DispatchQueue`, `StreamHub`, `UpstreamProvider`, `CoordinationDo`, `EmailService`), trips fail-fast circuits (`POST /internal/isolation/dependencies/:dep/circuit`), fails closed on corrupt CMS Ops/Chat/Analytics JSON reads, isolates per-site reservation expiry errors, and marks ambiguous upstream timeouts `RunStatus::Unknown` (`UpstreamTimeoutAmbiguous`) without unsafe automatic retries.
5. **Tier 5 — Control-Plane Governance & RBAC**: Blocks self-service `Enterprise` tier escalations and above-ceiling quota overrides (`403 Forbidden`), pins optional bearer tokens to `(application_id, tenant_application_id)`, rejects suspended/quarantined/terminated principals at both container auth and Cloudflare Edge KV cache validation, and quarantines unrouted inbound email under `"__unrouted__"` without `"default"` slug squatting.

---

## 3. 12-Stage Tenant-Application Lifecycle & Generation Epoch Fencing

[`TenantApplicationInstallation`](../../src/domain/isolation/lifecycle.rs) implements an idempotent state machine covering all 12 operational stages:

- `Installed` -> `Configured` -> `Active` <-> `Degraded` / `Suspended` / `Quarantined` / `Recovering` / `Upgrading` -> `Uninstalled` (plus `Failed`).
- Transitions such as `Quarantine`, `Suspend`, `Restart`, `Rollback`, `Upgrade`, and `Uninstall` bump `generation_epoch += 1` monotonically.
- Queued execution messages ([`QueueMessage`](../../src/core/stream_queue.rs)) and ledger runs carry `installation_epoch`; both pre-execution workers and [`IIsolationRegistry::verify_and_acquire_execution_lease`](../../src/domain/interfaces/isolation.rs) reject stale-epoch work rather than executing superseded configurations or post-quarantine retries.

---

## 4. Boundary-Scoped Caching, Single-Flight & Idempotency

Cache and deduplication keys bind all three boundaries:

- **JoyRide Cache Scope**: [`HeavensFabric::boundary_scope_key`](../../src/core/isolation_guard.rs) produces `""` for unscoped default `federated-inference` compatibility and `"{application_id}:{tenant_application_id}"` for application/installation runs; [`ExecutionIdentityV1::from_submission_scoped`](../../src/core/joyride/identity.rs) hashes that scope into every SHA-256 identity key.
- **Single-Flight Coalescing**: [`SingleFlightCoordinator`](../../src/core/joyride/single_flight.rs) partitions inflight flights by `(tenant_id, boundary_scope, identity_key)`.
- **Idempotency Indexing**: [`D1Ledger::scoped_idempotency_key`](../../src/infrastructure/ledger_isolation.rs) scopes `Idempotency-Key` headers by `(tenant_id, application_id, tenant_application_id)`.
- **Tenant Efficiency Attribution**: [`HeavensFabric::efficiency_metrics_for_tenant`](../../src/core/isolation_guard.rs) isolates `/v1/cache/stats` `"efficiency"` telemetry per tenant.
