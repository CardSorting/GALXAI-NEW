<!-- [LAYER: UI] -->

# Commission 19: Tenant, Application & Tenant-Application Isolation Engineering Report

- **Commission Authority:** Executive Chair, MAJO ([`commission-19.md`](../commission-19.md))
- **Status:** Implemented and undergoing final verification across Rust (`DOMAIN`, `CORE`, `INFRASTRUCTURE`, `UI`), Cloudflare Workers/D1, Studio Frontend, and documentation
- **Related Records:** [KB-11](knowledgebase/11-tenant-application-isolation-and-fault-domains.md), [ADR-0009](adr/ADR-0009-three-boundary-tenant-application-isolation.md), [PB-006](playbooks/PB-006-tenant-application-quarantine-and-recovery.md), [KB-03](knowledgebase/03-security-and-tenant-isolation.md), [KB-04](knowledgebase/04-api-reference-and-delivery-modes.md)

---

## 1. Executive Summary & Three-Boundary Architecture

GALXAI previously anchored isolation primarily on `tenant_id` (`D1Ledger` ownership, AES-256-GCM credential envelopes, and HTTP RBAC checks). While effective at coarse tenant ownership, the initial Commission 19 audit identified coupling across shared runtime workloads, caches, CMS site routing, control-plane quotas, Edge KV/D1 caches, and client workspace state where an application defect, single installation collapse, or noisy tenant could leak telemetry, collide on namespaces, or degrade unrelated boundaries.

Commission 19 formalizes **three explicit, independently managed boundaries**:

1. **Tenant (`tenant_id`)**: Root security, credential (`AesGcmVault` key + AAD), billing/tier (`InferenceTierKind`), storage cap, queue fairness, and customer ownership boundary.
2. **Application (`application_id`)**: Deployable capability or platform module (`federated-inference`, `heav3ns-press-cms`, `cms-commerce-ops`, `cms-live-chat`, `cms-analytics`, `cms-email`, or `ApplicationOwnerScope::TenantOwned` tenant apps) with lifecycle (`Active`, `Degraded`, `Suspended`, `Retired`), provider/capability constraints, concurrency caps, and app circuits.
3. **Tenant-Application (`tenant_application_id`)**: Specific tenant installation (`TenantApplicationInstallation`) tying a tenant to an application with independent configuration, pool confinement (`allowed_pool_ids`), concurrency/daily budgets, linked CMS site bindings, auto-quarantine thresholds, and a monotonic **`generation_epoch`** fencing token.

**Central Guarantee:** One tenant-application collapsing auto-quarantines and fences *only that installation* via [`HeavensFabric::fence_boundary_resources`](../src/core/isolation_guard.rs) without collapsing sibling installations, the parent application, or other tenants; suspending a broken application rejects only traffic for that application without terminating unrelated applications or tenants.

### Failure-Domain & Blast-Radius Topology

```mermaid
flowchart TD
  Platform["Shared Platform Infra (Axum Router, Tokio Runtime, DispatchQueue, StreamHub, Cloudflare Worker)"] --> DepCircuits["Shared Dependency Circuits (D1Ledger, R2ObjectStore, UpstreamProvider, CoordinationDo, EmailService)"]
  DepCircuits --> TenantB["Tenant Boundary (tenant_id, AesGcmVault AAD, TenantLifecycleStatus, Fair Queue, CAS Quota)"]
  DepCircuits --> AppB["Application Boundary (application_id, ApplicationOwnerScope, ApplicationLifecycleStatus, App Circuit)"]
  TenantB --> InstB["Tenant-Application Boundary (tenant_application_id, generation_epoch, allowed_pool_ids, 12-Stage FSM)"]
  AppB --> InstB
  InstB --> Exec["Scoped Execution (JoyRide, SingleFlight, Idempotency-Key, QueueMessage, CMS Site / Chat / Ops)"]
  InstB -. "Collapse -> Auto-Quarantine & Fence" .-> Quarantine["Fenced Installation (epoch+1, Queue Purged, Cache Evicted, Waiters Aborted)"]
  TenantB -. "Sibling Installations" .-> Sibling["Unaffected Sibling Installations & Apps Remain Active"]
```

---

## 2. Five-Tier Classification (Initial Audit vs. Post-Remediation)

| Subsystem / Surface | Initial Audit Status | Post-Remediation Status | Enforcement & Code Anchor |
|---|---|---|---|
| **Tenant Credential & Encryption Vault** | Isolation already enforced | **Verified Isolated** | Per-tenant DEK/KEK + AAD ([`AesGcmVault`](../src/crypto.rs)) |
| **Inference Cache & Single-Flight** | Isolation partially enforced (omitted `app_id` / `inst_id` scope) | **Verified Isolated** | [`ExecutionIdentityV1::from_submission_scoped`](../src/core/joyride/identity.rs), [`SingleFlightCoordinator`](../src/core/joyride/single_flight.rs) |
| **Run Submission & Ledger Idempotency** | Isolation partially enforced (`Idempotency-Key` & `QueueMessage` unscoped) | **Verified Isolated** | [`D1Ledger::scoped_idempotency_key`](../src/infrastructure/ledger_isolation.rs), [`QueueMessage`](../src/core/stream_queue.rs) |
| **Token Pinning & Internal Secret Auth** | Isolation absent on app/inst token pinning; header trust too broad | **Verified Isolated** | `PlatformApiTokenRecord` `(application_id, tenant_application_id)` pinning, [`TenantId::parse`](../src/domain/identity.rs) |
| **Dispatch Queue Scheduling & Efficiency Stats** | Isolation limited by shared FIFO queue & global efficiency counters | **Partially Shared — Guarded** | Per-tenant fair round-robin [`DispatchQueue`](../src/core/stream_queue.rs), per-tenant [`efficiency_metrics_for_tenant`](../src/core/isolation_guard.rs) |
| **CAS / R2 Object Storage & Quota Caps** | Isolation limited by unbounded per-tenant CAS upload & CMS bundle GC | **Partially Shared — Guarded** | [`TenantResourceLimits`](../src/domain/isolation/boundaries.rs) CAS upload cap in [`cas_api.rs`](../src/ui/cas_api.rs) + bundle GC preservation |
| **Tier & Quota Self-Service Governance** | Isolation currently absent on self-service `Enterprise` & overrides | **Verified Isolated** | Anti-escalation in [`quota_api.rs`](../src/ui/quota_api.rs) (`403 Forbidden` without internal secret) |
| **CMS Apps, Slugs, SSE, Chat & Corrupt State** | Isolation partially enforced (default fallback, fail-open JSON load) | **Verified Isolated** | Reserved `"default"` slug guard, [`cms_site_resolver.rs`](../src/ui/cms_site_resolver.rs), `(tenant_id, app_id)` SSE scoping, fail-closed CMS readers |
| **Cloudflare Worker D1/KV/Queue/Email** | Isolation partially enforced (stale KV active cache, `"default"` email fallback) | **Partially Shared — Guarded** | [`0009_tenant_app_isolation.sql`](../cloudflare/migrations/0009_tenant_app_isolation.sql), [`worker_auth.ts`](../cloudflare/src/worker_auth.ts), [`worker_email.ts`](../cloudflare/src/worker_email.ts), [`worker.ts`](../cloudflare/src/worker.ts) |
| **Studio Frontend Workspace & Simulator** | Isolation dependent on application discipline (global `localStorage` keys) | **Conditionally Isolated** | Tenant-namespaced keys ([`workspace-storage.ts`](../frontend/src/lib/workspace-storage.ts)) & [`getSimulatorForTenant`](../frontend/src/lib/local-fabric-simulator.ts) |

---

## 3. Data Ownership & Access Control Matrix (13 Categories × 6 Questions)

| Category | 1. Owner | 2. Authorized Accessor(s) | 3. Enforcement Mechanism | 4. Owning Tenant / App Disabled | 5. Tenant-App Terminated (`Uninstalled` / `Quarantined`) | 6. Stale State / Async Cross-Boundary Prevention |
|---|---|---|---|---|---|---|
| **1. Tenant-owned records** (`tenants`, quotas, runs, usage) | Tenant (`tenant_id`) | Owning tenant principals & platform operator with `x-galxai-internal-secret` | `D1Ledger` tenant-keyed maps/SQL, [`extract_tenant`](../src/api.rs), RBAC middleware | Status transition fences new admissions (`503`) & cancels pending work | Only installation-scoped runs/leases terminate; tenant records stay intact | [`update_tenant_status`](../src/infrastructure/ledger_isolation.rs) synced to WAL/D1; Edge KV evicts inactive tenants immediately |
| **2. Application-owned records** (`ApplicationDefinition`, budgets, capabilities) | Platform (`Platform`) or owning Tenant (`TenantOwned`) | `Platform`: read by active tenants, mutated only via internal secret; `TenantOwned`: owning tenant only | [`authorize_app_read`](../src/ui/isolation_api.rs), [`ensure_app_visible`](../src/infrastructure/isolation_store.rs) (`CrossTenantAccess`) | `Suspended`/`Retired` blocks admissions (`503`) across all dependent installations | Uninstalling an installation leaves application definition untouched | `application_id` status checked both at admission and pre-claim worker lease acquisition |
| **3. Tenant-application configuration** (`config`, `allowed_pool_ids`, limits) | Owning Tenant within App boundary | Owning tenant principals & installation-pinned tokens matching `(tenant_id, tenant_application_id)` | [`IsolationStore`](../src/infrastructure/isolation_store_apps.rs) keyed by `(tenant_id, inst_id)`, [`check_principal_installation_scope`](../src/ui/isolation_api.rs) | Suspended tenant/app blocks config execution; read access obeys RBAC | Retained in snapshot/previous config during quarantine/suspend until `Uninstall`; blocked for reuse on stale tokens | `Configure`/`Upgrade`/`Rollback` bump or snapshot config; pool allowlists re-verified on every run submission |
| **4. Tenant-application runtime state** (leases, counters, `generation_epoch`, health) | Tenant-Application instance `(tenant_id, inst_id)` | Same Tenant-Application boundary & platform telemetry readers | [`IIsolationRegistry`](../src/domain/interfaces/isolation.rs), [`ExecutionBoundaryLeaseGuard`](../src/core/isolation_guard.rs) | Boundary fence purges queue messages, cancels pending runs, aborts inflight coordination | Increments `generation_epoch`, clears active leases, transitions to `Quarantined` or `Uninstalled` | Queued & retry messages carry `installation_epoch`; workers reject mismatched epochs before upstream execution |
| **5. Application-generated artifacts** (`cms_apps`, published bundles, manifests) | Tenant (`tenant_id`) inside CMS App (`app_id`) | Owning tenant; published artifacts readable publicly only if `Active` + published + non-default slug | Global `app_id` & slug uniqueness, [`check_cms_app_mutable`](../src/ui/cms_site_resolver.rs), [`verify_published_slug_liveness`](../src/ui/cms_site_resolver.rs) | Disabled tenant/app/linked installation blocks storefront/CMS writes & public serving (`503`/`404`) | Suspended/quarantined linked CMS installation blocks live mutation & serving without corrupting sibling sites | Delete cleanup sweeps analytics, chat, press, ops, and D1 mirrors; unpublished foreign `app_id == slug` cannot delete site state |
| **6. Files and object storage** (R2 blobs, CAS objects, CMS/ops state JSON) | Tenant (`tenant_id`) | Owning tenant only (`r2_cas_blob`, `cms/{type}/{slug}`) | Tenant-prefixed R2/CAS keys, [`cas_api.rs`](../src/ui/cas_api.rs) size cap before write, GC bundle protection | New uploads/executions blocked while existing stored bytes stay accounted to tenant | Orphan blobs eligible for per-tenant `garbage_collect_cas_blobs` while active published bundles stay pinned | Corrupt CMS Ops/Chat/Analytics JSON fails closed (`Err`) instead of overwriting live state with empty defaults |
| **7. Caches and distributed cache entries** (`JoyRide`, KV auth/cart/D1 tracking) | Owning `(tenant_id, app_id, inst_id)` | Matching tenant + boundary scope (or matched `order_token`/host for public edge views) | [`boundary_scope_key`](../src/core/isolation_guard.rs), [`worker_auth.ts`](../cloudflare/src/worker_auth.ts) active-status KV check, site-bound D1 tracking SQL | Tenant/app suspension evicts KV principal cache & [`fence_boundary_resources`](../src/core/isolation_guard.rs) evicts JoyRide scope | Quarantine/Restart/Upgrade/Uninstall invalidates installation JoyRide partition | Non-default apps include `app_id:inst_id` in SHA-256 `ExecutionIdentityV1`; edge tracking binds `site_slug` + `tenant_id` |
| **8. Queues and background jobs** (`DispatchQueue`, Cloudflare `DISPATCH_QUEUE`, cron) | Origin `(tenant_id, app_id, inst_id)` | Fair scheduler & worker consumer bound to job ownership | [`DispatchQueue`](../src/core/stream_queue.rs) tenant round-robin, `QueueMessage` epoch stamp, `cancel_queued_for_boundary` | Queue purge drops pending messages for fenced boundary without touching other tenants | Cancelled immediately by `fence_boundary_resources`; delayed redeliveries rejected on epoch mismatch | Worker consumer (`worker.ts`) drops `UNKNOWN`/terminal runs after attempt cap instead of infinite retry storms |
| **9. Database transactions and connections** (`D1Ledger` WAL/SQL, Cloudflare D1) | Platform D1 / WAL shared engine with per-row `tenant_id` ownership | Parameterized per-tenant / per-site queries via `ledger_*` & `worker_*` | Explicit `WHERE tenant_id = ?` (`tenant_id` column in `0009`), atomic WAL append + D1 mirror | Failed tenant transactions rollback cleanly without locking out sibling tenants | Pending transactions abort before claim via `settle_pre_claim_boundary_rejection` | `UpdateTenantStatus` mirrors both `status` and `lifecycle_status` (`ledger_trait.rs` / `ledger_hydration.rs`) |
| **10. Logs, events, and telemetry** (`IsolationAttributionEvent`, audit, efficiency metrics) | Owning Tenant (attributed by boundary/class) | Tenant security/ops readers (`accounts:read`) scoped to `principal.tenant_id` | [`list_attribution_events`](../src/infrastructure/isolation_store.rs), [`record_tenant_efficiency`](../src/core/isolation_guard.rs) | Disabled tenant/app/inst transitions emit attributed events (`fenced`/`rejected`) | Terminal/quarantine events preserved under bounded `MAX_ISOLATION_EVENTS_PER_TENANT` ring | `/v1/cache/stats` serves per-tenant efficiency metrics; attribution events filterable by `application_id` & `tenant_application_id` |
| **11. Credentials, secrets, and tokens** (API tokens, provider keys, CMS SSO/chat tokens) | Issuing Tenant (`tenant_id`) | Authenticated holder within permitted RBAC + `(application_id, tenant_application_id)` pin | Argon2id/PBKDF2 + SHA-256 token hashing, [`enforce_token_scope_for_run`](../src/api.rs), visitor capability SHA-256 | Suspended/quarantined tenant revokes runtime authentication across Rust API & Cloudflare Edge | Token pinned to uninstalled/quarantined boundary fails `403` / `503` on protected routes | `GALXAI_INTERNAL_SECRET` spoofing blocked; inactive Edge KV cached principals evicted immediately on next check |
| **12. Search indexes and derived data** (CMS catalog projections, analytics, syndication) | Owning Tenant & CMS Site | Storefront visitors (published/active catalog only) & tenant staff | [`cms_ops_isolation.rs`](../src/infrastructure/cms_ops_isolation.rs), site-scoped R2 analytics & hidden-nav filtering | Unpublished/suspended sites blocked at [`verify_published_slug_liveness`](../src/ui/cms_site_resolver.rs) | Quarantined linked installation halts serving stale/private projections | Site deletion removes analytics/chat/press projections so slug reuse cannot inherit prior derived data |
| **13. Temporary files and intermediate processing state** (single-flight inflight, Studio `localStorage`, reservation sweeps) | Owning Tenant / Boundary | Single-flight waiters inside same `(tenant_id, scope, identity_key)`; browser origin per tenant | [`SingleFlightCoordinator::abort_for_scope`](../src/core/joyride/single_flight.rs), [`workspace-storage.ts`](../frontend/src/lib/workspace-storage.ts), isolated reservation expiry | Aborted waiter notifications wake dependents cleanly with error rather than hanging | Single-flight inflight entries aborted with explicit reason on quarantine/suspension | Studio tenant switch switches storage key prefix (`galxai_workspace_v1:<tenant>`) and simulator instance (`getSimulatorForTenant`) |

---

## 4. Failure-Domain Containment & Lifecycle Design

### Scenarios Verified Against Commission Requirements

- **Scenario A — Tenant-Application Installation Collapse (`inst_bad` vs `inst_good`, `ten_b`)**: Consecutive failures (`consecutive_failures >= quarantine_failure_threshold`) automatically transition `inst_bad` to `InstallationLifecycleState::Quarantined`, increment `generation_epoch`, record `IsolationBoundaryKind::TenantApplication` attribution telemetry, and trigger `fence_boundary_resources`. Sibling installation `inst_good` (same tenant, same app) and unrelated tenant `ten_b` continue executing without interruption.
- **Scenario B — Application-Level Defect (`app_broken` vs `app_healthy`)**: Transitioning `app_broken` to `ApplicationLifecycleStatus::Suspended` immediately rejects submissions and pre-claim worker claims for `app_broken` with `503 boundary_unavailable` while `app_healthy` executes cleanly on the same tenant/pool infrastructure.
- **Scenario C — Tenant Resource Exhaustion & Suspension (`ten_flood` vs `ten_quiet`)**: Free-tier limits (`max_queue_depth = 32`, `max_storage_bytes = 64 MiB`) block excess flood submissions with `429 quota_exceeded`, [`DispatchQueue`](../src/core/stream_queue.rs) drains `ten_quiet` within the first two fair round-robin turns despite 32 queued `ten_flood` jobs, and suspending `ten_flood` fences only `ten_flood` resources while returning `503 boundary_unavailable` for new `ten_flood` requests.
- **Scenario D — Shared Dependency Circuits, Cron Isolation & `UNKNOWN` Safety**: Tripping `SharedDependencyKind::D1Ledger` fails fast cleanly while restoring upon reset; CMS Ops reservation expiry sweeps (`expire_all_expired_reservations`) isolate corrupt/failing sites so unrelated healthy tenants' expirations still commit; provider timeouts settle to `RunStatus::Unknown` (`UpstreamTimeoutAmbiguous`) without unsafe blind retries across workers.

### 12-Stage Tenant-Application Lifecycle & Generation Epoch Fencing

[`TenantApplicationInstallation`](../src/domain/isolation/lifecycle.rs) governs transitions across `Installed`, `Configured`, `Active`, `Degraded`, `Failed`, `Suspended`, `Quarantined`, `Recovering`, `Upgrading`, and `Uninstalled` via idempotent actions (`Configure`, `Activate`, `Suspend`, `Quarantine`, `Restart`, `Recover`, `Upgrade`, `Rollback`, `Uninstall`). Fencing transitions (`Suspend`, `Quarantine`, `Restart`, `Recover`, `Upgrade`, `Rollback`, `Uninstall`) atomically increment `generation_epoch += 1` so stale queued or delayed redelivered jobs carrying an older epoch are settled safely prior to claim instead of re-executing under superseded configuration.

---

## 5. Prioritized Findings & Implemented Remediations

1. **P0 — Token Scope & Internal Secret Boundaries (`src/api.rs`, `src/ui/auth_api.rs`, `cloudflare/src/worker_auth.ts`)**: Added `(application_id, tenant_application_id)` pinning on API tokens; enforced `TenantId::parse` on `x-galxai-tenant-id` internal headers; enabled platform-operator `/v1/isolation/*` internal-secret passthrough (without `x-galxai-tenant-id`) while keeping Edge tenant RBAC strict; evicted inactive/suspended tenants on Edge KV cache hits.
2. **P0 — Cache, Single-Flight & Idempotency Namespace Collisions (`src/core/joyride/`, `src/infrastructure/ledger_isolation.rs`, `src/core/isolation_guard.rs`)**: Scoped `ExecutionIdentityV1`, `SingleFlightCoordinator`, `D1Ledger::scoped_idempotency_key`, and `/v1/cache/stats` `"efficiency"` telemetry by `(tenant_id, application_id, tenant_application_id)`.
3. **P1 — Self-Service Tier & Quota Escalation (`src/ui/quota_api.rs`, `src/ui/cas_api.rs`)**: Blocked unprivileged `PUT /v1/quotas/tier` upgrades to `Enterprise` and above-ceiling `custom_*` overrides (`403 Forbidden`); enforced tier CAS storage ceilings before writes in [`cas_api.rs`](../src/ui/cas_api.rs) while preserving published CMS bundles in CAS GC.
4. **P1 — CMS Site Ownership, Corrupt State & Edge Email/Queue Containment (`src/ui/cms_site_resolver.rs`, `src/infrastructure/cms_*.rs`, `cloudflare/src/worker_{commerce,email}.ts`, `cloudflare/migrations/0009_tenant_app_isolation.sql`)**: Blocked reserved `"default"` slugs and cross-tenant CMS `app_id`/slug collisions, scoped SSE & presence by `(tenant_id, app_id)`, switched CMS Ops/Chat/Analytics corrupt JSON handling to fail-closed, quarantined unrouted inbound email under `"__unrouted__"`, capped Edge queue retries and skipped `UNKNOWN`/terminal redelivery loops, and added tenant-namespaced storage + per-tenant simulator instances in Studio (`frontend/src/lib/{workspace-storage,local-fabric-simulator}.ts`).

---

## 6. Adversarial Verification & Test Results

- **Rust Commission 19 Suite ([`tests/c19_suite.rs`](../tests/c19_suite.rs))**: **9 passed, 0 failed** (`0.32s`):
  - [`boundary_and_data_isolation.rs`](../tests/c19_mods/boundary_and_data_isolation.rs) (**4 passed**): Cross-tenant inference/quota/cache/CAS/audit, cross-tenant CMS Ops/SSO/delete/chat/SSE/corrupt-fail-closed, cross-application token/JoyRide/SingleFlight/idempotency, and cross-installation pool/budget/health isolation (Commission §10 #1, #2, #3, #7, #8, #13).
  - [`fault_containment_and_lifecycle.rs`](../tests/c19_mods/fault_containment_and_lifecycle.rs) (**5 passed**): Scenarios A–D fault containment, fair `DispatchQueue` scheduling, tenant suspension fencing, shared dependency circuit breakers, isolated cron sweeps, `UNKNOWN` timeout safety, and 12-stage lifecycle + `generation_epoch` stale-redelivery fencing (Commission §10 #4–#7, #9–#13).
- **Full GALXAI Rust Suite (`cargo test`)**: **270 passed, 0 failed** (`30` lib + `3` bin + `160` `acceptance` + `9` `c19_suite` + `24` `cms_suite` + `44` `platform_suite`, `7.83s` warm).
- **Cloudflare Edge & D1 Isolation ([`cloudflare/tests/worker-c19-isolation.test.mjs`](../cloudflare/tests/worker-c19-isolation.test.mjs))**: Included in `npm run verify:worker` (**3 passed, 0 failed**, `tsc` 0 errors) verifying KV active-tenant eviction, `/v1/isolation/*` RBAC, `"__unrouted__"` inbound email quarantine, and queue non-retry of `UNKNOWN`/terminal runs.
- **Studio Frontend Isolation ([`frontend/tests/c19-workspace-isolation.test.ts`](../frontend/tests/c19-workspace-isolation.test.ts))**: Included in `npm run verify:frontend` (**50 passed, 0 failed**, `tsc` 0 errors, Vite build green) verifying tenant-namespaced workspace storage and isolated per-tenant simulator instances.
- **Companion `HEAV3NS-PRESS` (`npm run verify:press`)**: **81 passed, 0 failed** (`46` unit + `35` integration).

See [`../VALIDATION_REPORT.md`](../VALIDATION_REPORT.md) for the complete verification log.

---

## 7. Known Architectural Limitations

- **Logical Isolation Over Shared Edge Stores**: Cloudflare D1 (`0009_tenant_app_isolation.sql`) and R2 store multi-tenant rows/objects in shared backing resources partitioned by `tenant_id`, key prefix, and SQL predicates rather than provisioning physically separate D1 databases or R2 buckets per tenant.
- **In-Process Container Execution**: Application and tenant-application runtime containment inside the Rust worker process relies on async lease guards, circuit breakers, bounded channels, and fair round-robin queues rather than per-installation OS namespaces or micro-VMs.
- **Live Cloud Email / Deployment**: Worker and D1 behaviors are verified against local Worker harnesses and mock D1/KV/REST bridges; live Cloudflare account deployment applies `0009_tenant_app_isolation.sql` via Wrangler migration pipelines.
