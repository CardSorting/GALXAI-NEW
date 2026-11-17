<!-- [LAYER: UI] -->

# HEAV3NS Knowledgebase

The **HEAV3NS Knowledgebase** documents the current Rust implementation and distinguishes executable in-process behavior from intended external-service architecture and synthetic research. `D1Ledger`, `R2ObjectStore`, `DispatchQueue`, and provider adapters are local implementations; they do not connect to Cloudflare or live providers.

---

## Knowledgebase Articles

| ID | Article | Primary Code Modules | Summary |
| :--- | :--- | :--- | :--- |
| **KB-01** | [**System Architecture & Current Implementation Boundary**](01-system-architecture.md) | [`lib.rs`](../../src/lib.rs), [`execution.rs`](../../src/execution.rs), [`federation.rs`](../../src/federation.rs) | Five code zones, in-process execution path, local adapter limits, and offline research boundary. |
| **KB-02** | [**Domain Model, Aggregates & State Machine**](02-domain-model-and-state-machine.md) | [`src/domain/`](../../src/domain/mod.rs) | Pure DDD Aggregates (`Shard`, `WorkloadPool`, `ExecutionRun`), 14-state `RunStatus` transitions, `Specification<T>` rules, and `FabricDomainEvent`. |
| **KB-03** | [**Security, Cryptography & Tenant Isolation**](03-security-and-tenant-isolation.md) | [`crypto.rs`](../../src/crypto.rs), [`plumbing/crypto.rs`](../../src/plumbing/crypto.rs), [`domain/identity.rs`](../../src/domain/identity.rs) | Per-tenant key derivation, `AES-256-GCM` with `tenant/shard/rev` AAD, UUIDv4 nonces, secret serialization redaction, and multi-tenant isolation boundaries. |
| **KB-04** | [**HTTP API Reference & Delivery Modes**](04-api-reference-and-delivery-modes.md) | [`api.rs`](../../src/api.rs), [`storage.rs`](../../src/storage.rs) | Local Axum REST/SSE contract, in-process event/result replay model, and HTTP error mapping. |
| **KB-05** | [**JoyRide Execution Cache & Joy-Zoning v10**](05-joyride-cache-and-joy-zoning.md) | [`core/joyride/`](../../src/core/joyride/mod.rs), [`plumbing/joy_zoning.rs`](../../src/plumbing/joy_zoning.rs), [`plumbing/sync.rs`](../../src/plumbing/sync.rs) | Hot execution cache budgets, canonical SHA-256 keys, `SharedState<T>` poison recovery, and 5-layer Joy-Zoning architectural linting. |
| **KB-06** | [**Execution Strategies & Candidate Study**](06-execution-strategies-and-candidate-study.md) | [`domain/simulation.rs`](../../src/domain/simulation/mod.rs), [`production_candidate.rs`](../../src/core/simulation/production_candidate.rs), [`capacity_study.rs`](../../src/core/simulation/capacity_study.rs) | Implemented offline candidates, selectors, predeclared gates, Commission 13 capacity result, and evidence limits. |
| **KB-07** | [**CMS Link-in-Bio, QR, NFC & Analytics**](07-cms-link-in-bio-qr-nfc-and-analytics.md) | [`domain/cms/analytics.rs`](../../src/domain/cms/analytics.rs), [`plumbing/qr.rs`](../../src/plumbing/qr.rs), [`infrastructure/cms_analytics.rs`](../../src/infrastructure/cms_analytics.rs), [`ui/cms_bio_renderer.rs`](../../src/ui/cms_bio_renderer.rs) | Zero-maintenance Link-in-Bio (`/bio`), ISO/IEC 18004 QR SVG/PNG, Web NFC (`NDEFReader`), vCard 3.0 (`/contact.vcf`), and Visitor/Channel Analytics (`/admin`). |
| **KB-08** | [**CMS Live Messenger Chat & Owner Inbox**](08-cms-live-messenger-chat-and-owner-inbox.md) | [`domain/cms/chat.rs`](../../src/domain/cms/chat.rs), [`infrastructure/cms_chat.rs`](../../src/infrastructure/cms_chat.rs), [`ui/cms_chat_api.rs`](../../src/ui/cms_chat_api.rs), [`ui/cms_messenger_renderer.rs`](../../src/ui/cms_messenger_renderer.rs) | Contact-page Messenger chat, floating drawer & proactive teaser, O(1) multi-tenant SSE, private internal notes, AI draft copilot, tags, visitor trail, Away auto-reply, and CSAT. |
| **KB-09** | [**CMS Enterprise Admin Panel, Auth & RBAC**](09-cms-admin-panel-rbac-auth-and-enterprise-ops.md) | [`domain/cms/ops_auth.rs`](../../src/domain/cms/ops_auth.rs), [`infrastructure/cms_ops.rs`](../../src/infrastructure/cms_ops.rs), [`infrastructure/cms_ops_email.rs`](../../src/infrastructure/cms_ops_email.rs), [`ui/cms_ops_api.rs`](../../src/ui/cms_ops_api.rs), [`ui/cms_portal_cart.rs`](../../src/ui/cms_portal_cart.rs), [`ui/cms_portal_orders.rs`](../../src/ui/cms_portal_orders.rs), [`ui/cms_portal_renderer.rs`](../../src/ui/cms_portal_renderer.rs) | Separated Customer CMS Users vs Staff Admin Roles, salted password Auth & Owner SSO, interactive SSR `/portal` & SPA `#/portal` cart/sync/checkout/order-status/tracking/reorder flows, Studio `/admin/:appId` `OrderLifecycleDrawer`, Cloudflare D1/KV edge caching, Cloudflare Email Service Beta, and Commission 16–18 workflows. |
| **KB-10** | [**End-to-End User Journey & Self-Service Auth**](10-end-to-end-user-journey-evaluation.md) | [`domain/auth/`](../../src/domain/auth/mod.rs), [`core/auth.rs`](../../src/core/auth.rs), [`ui/auth_api.rs`](../../src/ui/auth_api.rs), [`e2e-journey-eval.mjs`](../../bin/e2e-journey-eval.mjs) | Self-service platform signup/login, 6-role RBAC route enforcement, cross-origin Studio/SSR routing, and 10-stage full-stack Chromium + Rust E2E evaluation. |

---

## Architectural Invariants

1. **Zero Cross-Tenant Credential Sharing**: Every `Shard` belongs to exactly one `tenant_id`. A `WorkloadPool` can only reference shards owned by the same `tenant_id` (enforced by [`D1Ledger::upsert_pool`](../../src/ledger.rs#L86-L111)).
2. **Fresh Capability Evidence Required Before Admission**: Possessing a provider API key does not imply access to every model. [`Shard::supports`](../../src/domain/shard.rs#L90-L100) checks `ModelEvidence::is_fresh_at(now)` and verifies that all required capabilities are present.
3. **Eligibility vs. Load Separation**: [`PoolCoordinatorDO::acquire_lease`](../../src/federation.rs#L136-L255) distinguishes unsupported capabilities (`FabricError::UnsupportedCapability` -> `HTTP 422`) from transient capacity/cooldown exhaustion (`FabricError::NoAvailableCapacity` -> `HTTP 503`).
4. **Client Disconnect Within a Running Process**: A client disconnect does not own or cancel the in-process `ExecutionRun`; this does not establish survival across process loss because current state and artifact adapters are volatile.
5. **No Blind Retry in the Execution Model**: Injected provider timeouts and runner-failure paths transition ambiguous runs to `RunStatus::Unknown` rather than re-enqueueing them. The provider adapter is simulated, and no live billing behavior is tested.

