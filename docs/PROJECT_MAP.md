<!-- [LAYER: UI] -->
# GALXAI Project Map

This map describes the repository as organized today. The authoritative path-to-zone mappings are `stability.config.json` and `spider.spec.json`; keep this guide synchronized when either changes.

## Repository roots

| Path | Purpose |
|---|---|
| `src/domain/` | Domain model, formal ports, simulation records, composition policies, and attribution types |
| `src/core/` | Use-case orchestration, JoyRide, simulation engines, capacity studies, and production-candidate analysis |
| `src/execution.rs`, `src/federation.rs` | Execution lifecycle, queue coordination, pool routing, and federation composition |
| `src/crypto.rs`, `src/ledger.rs`, `src/providers.rs`, `src/storage.rs`, `Cargo.toml` | Concrete adapters and Rust dependency manifest |
| `src/plumbing/` | Stateless cryptographic primitives, synchronization helper, PRNG, and Joyzoning validator |
| `src/ui/`, `src/api.rs`, `src/main.rs` | CLI, HTTP endpoints, SSE delivery, and user-facing composition |
| `tests/` | Acceptance and integration scenarios |
| `bin/` | Joy CLI, architecture checker, docs checker, simulation runner, and Trinity utilities |
| `spec/` | Normative Joyzoning and system constraints (`DOMAIN`) |
| `workflows/` | Engineering procedures and implementation methods (`CORE`) |
| `docs/` | Reference, explanation, operations, decisions, incident learning, and research |
| `deliverables/` | Reviewed presentation and report artifacts |

## Zone ownership

| Zone | Paths | Allowed responsibility |
|---|---|---|
| `DOMAIN` | `src/domain/**`, `spec/**` | Pure rules, entities, value objects, specifications, events, interfaces, and normative constraints |
| `CORE` | `src/core/**`, `src/execution.rs`, `src/federation.rs`, `src/lib.rs`, `workflows/**` | Application orchestration and domain use cases; delegate I/O through ports |
| `INFRASTRUCTURE` | `src/crypto.rs`, `src/ledger.rs`, `src/providers.rs`, `src/storage.rs`, `Cargo.toml` | Concrete adapters implementing domain-owned contracts and Rust dependency manifest |
| `PLUMBING` | `src/plumbing/**` | Stateless, context-free primitives with no dependency on higher zones |
| `UI` | `src/ui/**`, `src/api.rs`, `src/main.rs`, `tests/**`, `bin/**`, root Markdown, `docs/**` | Interfaces, tests, tooling, and human-facing documentation |

## Important module groups

### Domain

- `src/domain/auth/`: self-service account/tenant signup, login, scoped API tokens, audit records, 6-role RBAC permissions, and public CMS route matching (`roles.rs`, `models.rs`, `sessions.rs`, `tokens.rs`, `records.rs`).
- `src/domain/isolation/`: Tenant, Application, and Tenant-Application installation boundary models, 12-stage lifecycle FSM, fault classifications, health telemetry, and shared dependency circuits (`boundaries.rs`, `faults.rs`, `health.rs`, `lifecycle.rs`, `requests_app.rs`, `requests_lifecycle.rs`, `telemetry.rs`).
- `src/domain/interfaces/`: adapter and orchestration contracts (`mod.rs`, `cms_ops_bridge.rs`, `isolation.rs`).
- `src/domain/cms/`: multi-tenant `HEAV3NS-PRESS` / `HEAV3NS-MICRO` CMS models, policies, runtime manifests, zero-maintenance analytics/Link-in-Bio domain logic (`analytics.rs`), Live Messenger chat (`chat.rs`, `chat_commands.rs`), Enterprise Admin/RBAC & Unified Commerce (`ops_auth.rs`, `ops_commerce/` incl. `part7.rs` order status/stepper/tracking views and `part8.rs` Cloudflare email/cart-sync contracts, `ops_commerce_ext/`, `ops_support/`, `ops_commands/`), Commission 18 Product Domain Integrity (`product_domain/`, `product_contracts/`, `product_commands/`), and Commission 20 Microsite Theme & Marketplace System (`themes/{tokens,templates,manifest,marketplace,marketplace_filter,binding,commands,community,community_commands,community_responses,responses,validation,catalog_a..catalog_h,catalog_enrichment,ml,ml_recommend}.rs` + `src/domain/interfaces/cms_themes.rs`).
- `src/domain/commission12/`: provider execution profiles, price assumptions, and replay records.
- `src/domain/composition/`: workload composition policy and decision models.
- `src/domain/mechanism_attribution/`: contribution and interaction attribution types.
- `src/domain/simulation/mod.rs`, `src/domain/predictive/mod.rs`, `src/domain/production_infrastructure.rs`: simulation and production-candidate domain models.

### Core & Infrastructure

- `src/core/joyride/`: identity, cache, compression, summaries, statistics, and single-flight coordination.
- `src/core/simulation/`: workloads, schedulers, fault injection, comparative studies, reporting, economics, and saturation/capacity studies.
- `src/core/{stream_queue,sync_runner,reconciliation,async_runner,isolation_guard,cms_themes,cms_theme_marketplace,cms_theme_overlay}.rs`: `StreamHubDO`, `DispatchQueue` (fair tenant round-robin + boundary cancellation), `CmsChatSignal`, sync/async worker runners, stall/timeout reconciliation, three-boundary resource fencing & execution lease guards, and `HeavensFabric` theme catalog/binding/overlay-parity/community/ML/rollback orchestration.
- `src/core/auth.rs`: platform self-service signup, login, logout, trusted Edge principal resolution, scoped API tokens, and RBAC authorization.
- `src/execution.rs` and `src/federation.rs`: durable run submission/orchestration, transactional outbox flushing, and cross-pool atomic shard lease federation.
- `src/infrastructure/`: `cas_store` (`O(N)` CAS GC preserving published CMS bundles & per-tenant storage accounting), `isolation_store*` (`IIsolationRegistry`, 12-stage installation FSM, circuit breakers & health reports), `ledger_isolation` (tenant status governance & boundary-scoped idempotency), `cms_analytics` (Link-in-Bio/channel analytics), `cms_chat` (R2-backed live chat threads, capability isolation & presence), `cms_theme_store` & `cms_theme_community` (`ICmsThemeRegistry` R2-backed theme catalog, SemVer, revision history & community reactions/favorites/reviews), `cms_ops*` (`cms_ops_isolation` verified tenant binding/deletion & fault-contained reservation expiry, Auth/RBAC, Catalog, Commerce, Settlement/Payments/Webhooks, Fulfillment, Order Tracking & Reorder `cms_ops_order_tracking.rs`, Transactional/Inbound Email `cms_ops_email.rs` & D1 Mirror `cms_ops_email_d1.rs`, Product Admin/Discovery/Imports/Projections/Relations & Service), `cloudflare_email.rs` (Cloudflare Email Service REST & Worker binding bridge), `cf_coordination`, `r2_coherence` (`multi_thread` `BRIDGE_RT` sync CF bridge & atomic R2 leases), `press_bridge*` (`ICmsBridge`, including `press_bridge_themes.rs` bidirectional dual-sync), `cloudflare`, `endpoint_safety` (SSRF & DNS IP validation), `ledger_auth` (Argon2id accounts, RBAC tokens & WAL/D1 auth sync), `ledger_ops`, `ledger_quota`, `ledger_snapshot`, `ledger_trait`, `distributed` (bounded RESP2), and `sse_dialects`/`sse_stream`.
- `cloudflare/src/` & `cloudflare/`: `worker.ts`, `worker_edge.ts`, `worker_commerce.ts` (KV/D1 cart caching, tenant-verified & site-bound D1 order tracking / portal sessions, edge reorder guards), `worker_email.ts` (`[[send_email]]` outbound bridge & `email()` MIME inbound unrouted quarantine/auto-responder/dedup), `worker_auth.ts`, `worker_auth_routes.ts` (PBKDF2-SHA256 signup/login/logout/token issuance + D1/KV principal auth with immediate suspended-tenant eviction, `/v1/isolation/*` & `/v1/cms/themes*` RBAC, public CMS storefront & `theme.css` exemptions), `migrations/0007_edge_commerce_and_email.sql`, `migrations/0008_d1_state_version_and_email_dedup.sql`, `migrations/0009_tenant_app_isolation.sql`, `migrations/0010_cms_themes_and_bindings.sql`, `migrations/0011_cms_theme_marketplace_community.sql`, `tests/{worker-commerce-email,worker-c19-isolation,worker-c20-themes}.test.mjs`, `durable_objects.ts`, and `shared.ts`.
- `frontend/src/lib/`: `workspace-storage.ts` (tenant-namespaced client storage), `local-fabric-simulator.ts` (tenant-scoped simulator instances), `platform-auth-client.ts` (signup/login/token/audit API client), `site-urls.ts` (cross-origin `resolveBackendPath`/`resolveBackendOrigin`), `galxai-wire.ts` (frontend wire-protocol normalization and chunked SSE reader), `preview-sandbox.ts` (strict iframe sandbox & `postMessage` origin/source guard), `tsx-strip.ts` (literal/comment/regex-masked TypeScript transpilation), `tsx-preview.ts` (SVG XMLNS-aware sandboxed VDOM mount), `admin-ops-client.ts`, `admin-order-ops.ts`, `cms-cart-sync-source.ts`, `cms-portal-source.ts`, `cms-order-views-source.ts`, `cms-app-source.ts` & `cms-app-sections-source.ts`, `cms-theme-catalog.ts` (`cms-theme-catalog-{types,data,extra,extra2}.ts`), `cms-theme-community-sim.ts`, `cms-theme-{artwork,preview-styles,preview-html}.ts`, `cms-theme-client.ts`, `workspace-theme-ops.ts`, and `routes.ts`.
- `frontend/src/components/`: Workspace Studio (`CmsStudioPane.tsx`, `CmsDesignPanel.tsx`, `CmsThemeTokenControls.tsx`, `CmsThemeGallery.tsx`, `CmsThemePreviewModal.tsx`, `CmsThemeCompareModal.tsx`, `PreviewToolbar.tsx`, `WorkspaceView.tsx`) and Marketplace (`ThemeMarketplaceRoutes.tsx`, `ThemeSiteContextBar.tsx`, `ThemesMarketplacePage.tsx`, `ThemeCollectionsPage.tsx`, `ThemeDetailPage.tsx`, `ThemeFullPreviewPage.tsx`).
- `tests/`: 4 consolidated integration/acceptance binaries (`acceptance.rs` with `acceptance_mods/`, `c19_suite.rs` with `c19_mods/`, `cms_suite.rs` with `cms_mods/` incl. `cms_c20_{themes,community}.rs`, and `platform_suite.rs` with `platform_mods/`) plus shared helpers under `tests/common/` (`acceptance_harness.rs`, `c17_harness.rs`, `c18_harness.rs`, `c19_harness.rs`, `cloudflare_mocks.rs`, `env_guard.rs`, `zenith_harness.rs`), alongside `frontend/tests/{c19-workspace-isolation,c20-themes,order-ux-routing,zenith-cycle4}.test.ts` and `cloudflare/tests/{worker-commerce-email,worker-c19-isolation,worker-c20-themes}.test.mjs`.

### Plumbing & UI HTTP

- `src/plumbing/`: `crypto`, `html`, `prng`, `qr` (ISO/IEC 18004 V1–V14 ECC-M SVG encoder), `sync`, and `joy_zoning`.
- `src/ui/`: `auth_api` (`/v1/auth/*`, RBAC & local CORS middleware), `isolation_api` (`/v1/isolation/*` & `/internal/isolation/*`), `quota_api` (`/v1/quotas*`, `/v1/shards/:id/quota` anti-escalation), `cms_site_resolver`, `cas_api`, `cms_api`, `cms_theme_api`, `cms_theme_community_api`, `cms_theme_css`, `cms_chat_api`, `cms_ops_api`, `cms_ops_c17_api`, `cms_ops_c18_api`, `cms_portal_cart`, `cms_portal_orders`, `cms_portal_renderer`, `cms_renderer`, `cms_renderer_sections`, `cms_messenger_renderer`, `cms_bio_renderer`, `cms_host`, `cms_nav`, and `cms_feeds`.

### Documentation collections

- `docs/knowledgebase/`: stable architecture, domain, security, API, and JoyRide reference.
- `docs/wiki/`: tutorials, concepts, and troubleshooting.
- `docs/adr/`: durable architecture decisions and template.
- `docs/playbooks/`: on-call and operator procedures.
- `docs/post-mortems/`: incident and fault-injection learning, including the template.
- `docs/COMMISSION-*`: method reports, traces, model outputs, and claim reviews.
- `spec/` and `workflows/`: normative rules and engineering methods.

## Dependency direction

```text
              UI
              │
              ▼
       CORE ──► DOMAIN ◄── INFRASTRUCTURE
                         │
                         ▼
                     PLUMBING
```

`PLUMBING` is a leaf dependency layer. `INFRASTRUCTURE` implements interfaces owned by `DOMAIN`; it does not own domain policy. `CORE` coordinates domain behavior and ports. `UI` captures intent and presents state.

## Updating this map

When a module is added, moved, or changes zone ownership, update this file, `stability.config.json`, and `spider.spec.json` in the same change. Run `node bin/joy-check.mjs . --theme strict` and `npm run docs:check` before review.
