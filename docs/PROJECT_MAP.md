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
- `src/domain/interfaces/`: adapter and orchestration contracts (`mod.rs`, `cms_ops_bridge.rs`).
- `src/domain/cms/`: multi-tenant `HEAV3NS-PRESS` / `HEAV3NS-MICRO` CMS models, policies, runtime manifests, zero-maintenance analytics/Link-in-Bio domain logic (`analytics.rs`), Live Messenger chat (`chat.rs`, `chat_commands.rs`), Enterprise Admin/RBAC & Unified Commerce (`ops_auth.rs`, `ops_commerce/` incl. `part7.rs` order status/stepper/tracking views and `part8.rs` Cloudflare email/cart-sync contracts, `ops_commerce_ext/`, `ops_support/`, `ops_commands/`), and Commission 18 Product Domain Integrity (`product_domain/`, `product_contracts/`, `product_commands/`).
- `src/domain/commission12/`: provider execution profiles, price assumptions, and replay records.
- `src/domain/composition/`: workload composition policy and decision models.
- `src/domain/mechanism_attribution/`: contribution and interaction attribution types.
- `src/domain/simulation/mod.rs`, `src/domain/predictive/mod.rs`, `src/domain/production_infrastructure.rs`: simulation and production-candidate domain models.

### Core & Infrastructure

- `src/core/joyride/`: identity, cache, compression, summaries, statistics, and single-flight coordination.
- `src/core/simulation/`: workloads, schedulers, fault injection, comparative studies, reporting, economics, and saturation/capacity studies.
- `src/core/{stream_queue,sync_runner,reconciliation,async_runner}.rs`: `StreamHubDO`, `DispatchQueue`, `CmsChatSignal`, sync/async worker runners, and stall/timeout reconciliation.
- `src/core/auth.rs`: platform self-service signup, login, logout, trusted Edge principal resolution, scoped API tokens, and RBAC authorization.
- `src/execution.rs` and `src/federation.rs`: durable run submission/orchestration, transactional outbox flushing, and cross-pool atomic shard lease federation.
- `src/infrastructure/`: `cas_store` (`O(N)` CAS GC & on-disk manifest read-through), `cms_analytics` (Link-in-Bio/channel analytics), `cms_chat` (R2-backed live chat threads, capability isolation & presence), `cms_ops*` (Auth/RBAC, Catalog, Commerce, Settlement/Payments/Webhooks, Fulfillment, Order Tracking & Reorder `cms_ops_order_tracking.rs`, Transactional/Inbound Email `cms_ops_email.rs` & D1 Mirror `cms_ops_email_d1.rs`, Product Admin/Discovery/Imports/Projections/Relations & Service), `cloudflare_email.rs` (Cloudflare Email Service REST & Worker binding bridge), `cf_coordination`, `r2_coherence` (`multi_thread` `BRIDGE_RT` sync CF bridge & atomic R2 leases), `press_bridge*` (`ICmsBridge`), `cloudflare`, `endpoint_safety` (SSRF & DNS IP validation), `ledger_auth` (Argon2id accounts, RBAC tokens & WAL/D1 auth sync), `ledger_ops`, `ledger_quota`, `ledger_snapshot`, `ledger_trait`, `distributed` (bounded RESP2), and `sse_dialects`/`sse_stream`.
- `cloudflare/src/` & `cloudflare/`: `worker.ts`, `worker_edge.ts`, `worker_commerce.ts` (KV/D1 cart caching, anti-poisoning D1 order tracking cache, edge reorder guards), `worker_email.ts` (`[[send_email]]` outbound bridge & `email()` MIME inbound auto-responder/dedup), `worker_auth.ts`, `worker_auth_routes.ts` (PBKDF2-SHA256 signup/login/logout/token issuance + D1/KV principal auth, active tenant/account filtering, public CMS storefront exemptions), `migrations/0007_edge_commerce_and_email.sql`, `migrations/0008_d1_state_version_and_email_dedup.sql`, `tests/worker-commerce-email.test.mjs`, `durable_objects.ts`, and `shared.ts`.
- `frontend/src/lib/`: `platform-auth-client.ts` (signup/login/token/audit API client), `site-urls.ts` (cross-origin `resolveBackendPath`/`resolveBackendOrigin`), `galxai-wire.ts` (frontend wire-protocol normalization and chunked SSE reader), `preview-sandbox.ts` (strict iframe sandbox & `postMessage` origin/source guard), `tsx-strip.ts` (literal/comment/regex-masked TypeScript transpilation), `tsx-preview.ts`, `admin-ops-client.ts`, `admin-order-ops.ts`, `cms-cart-sync-source.ts`, `cms-portal-source.ts`, and `cms-order-views-source.ts`.
- `tests/`: decomposed integration/acceptance targets (`acceptance*.rs`, `cloudflare_coordination.rs`, `cloudflare_native.rs`, `cloudflare_quotas.rs`, `cms_bridge.rs`, `cms_bridge_bio_chat.rs`, `cms_c17_adversarial.rs`, `cms_c17_fulfillment_returns.rs`, `cms_c18_adversarial.rs`, `cms_c18_discovery_imports.rs`, `cms_cart_e2e.rs`, `cms_cloudflare_email_and_sync.rs`, `cms_order_ux_flows.rs`, `cms_domains.rs`, `cms_ops.rs`, `cms_ops_distributed.rs`, `cms_ops_hardening.rs`, `heav3ns_cloudflare_clients.rs`, `heav3ns_runtime.rs`, `platform_auth_journey.rs`, `zenith_cms_hardening.rs`, `zenith_commission_regressions.rs`, `zenith_cycle2_regressions.rs`, `zenith_cycle3_regressions.rs`, `zenith_cycle4_regressions.rs`, `zenith_hardening.rs`) with shared helpers under `tests/common/`, plus `frontend/tests/{order-ux-routing,zenith-cycle4}.test.ts` and `cloudflare/tests/worker-commerce-email.test.mjs`.

### Plumbing & UI HTTP

- `src/plumbing/`: `crypto`, `html`, `prng`, `qr` (ISO/IEC 18004 V1–V14 ECC-M SVG encoder), `sync`, and `joy_zoning`.
- `src/ui/`: `auth_api` (`/v1/auth/*`, RBAC & local CORS middleware), `cas_api`, `cms_api`, `cms_chat_api`, `cms_ops_api`, `cms_ops_c17_api`, `cms_ops_c18_api`, `cms_portal_cart`, `cms_portal_orders`, `cms_portal_renderer`, `cms_renderer`, `cms_renderer_sections`, `cms_messenger_renderer`, `cms_bio_renderer`, `cms_host`, `cms_nav`, and `cms_feeds`.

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
