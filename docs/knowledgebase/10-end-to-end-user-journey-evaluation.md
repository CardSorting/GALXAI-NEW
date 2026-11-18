<!-- [LAYER: UI] -->

# KB-10: End-to-End User Journey Verification & Self-Service Auth

> **Implementation boundary:** This article documents the self-service platform authentication/RBAC layer, cross-origin URL resolution fixes, and full-stack browser + Rust verification executed against local Axum (`galxai serve --local`), built Vite assets (`vite preview`), and a loopback OpenAI-compatible SSE server. It does not claim live Cloudflare deployment or external provider SLAs.

---

## 1. End-to-End Flow Architecture

### 1.1 Self-Service Platform Authentication & RBAC

Platform workspaces are provisioned dynamically via `POST /v1/auth/signup` and authenticated via `POST /v1/auth/login` or role-scoped API tokens (`POST /v1/auth/tokens`):

- **Domain Contracts ([`src/domain/auth/`](../../src/domain/auth/mod.rs))**: Defines six canonical roles (`tenant_owner`, `security_admin`, `platform_operator`, `inference_developer`, `auditor_readonly`, `service_worker`), `permissions_for_platform_role`, `is_public_cms_route`, `required_platform_permission`, and pure email/tenant-slug validators (`roles.rs`, `models.rs`, `sessions.rs`, `tokens.rs`, `records.rs`).
- **Ledger Persistence & Mirroring ([`src/ledger.rs`](../../src/ledger.rs), [`src/infrastructure/ledger_auth.rs`](../../src/infrastructure/ledger_auth.rs))**: Stores `platform_accounts`, `platform_tenants`, `platform_api_tokens`, and `platform_audit_log` across `d1_wal.jsonl` and snapshot compaction with OWASP Argon2id password hashing, constant-time dummy verification on unknown emails, and D1 SQL mirroring.
- **Core Orchestration & HTTP Middleware ([`src/core/auth.rs`](../../src/core/auth.rs), [`src/ui/auth_api.rs`](../../src/ui/auth_api.rs))**: Enforces route permissions via `rbac_middleware` (exempting `/v1/auth/signup`, `/v1/auth/login`, `is_public_cms_route`, and `x-portal-token`-only `/admin` requests), records `"denied"` decisions to `/v1/auth/audit`, and enables loopback HTTP CORS origins when `GALXAI_LOCAL=1`.
- **Cloudflare Edge Parity ([`cloudflare/migrations/0006_account_password_auth.sql`](../../cloudflare/migrations/0006_account_password_auth.sql), [`cloudflare/src/worker_auth_routes.ts`](../../cloudflare/src/worker_auth_routes.ts))**: Provides Edge PBKDF2-SHA256 (`100,000` iterations) signup, login, logout, scoped token issuance/listing, `TOKEN_CACHE` invalidation, and loopback CORS when `LOCAL_CONTAINER_URL` is configured.

### 1.2 Studio UI & Cross-Origin Navigation Fixes

- **Backend URL Resolution ([`frontend/src/lib/site-urls.ts`](../../frontend/src/lib/site-urls.ts))**: `resolveBackendPath` and `resolveBackendOrigin` route `/v1/cms/sites/:slug/{preview,bio,qr.svg,feed.json,sitemap.xml,llms.txt,rss.xml,portal}` links from the Studio SPA (`:5173` / `:4173`) to the configured `apiBaseUrl` backend origin.
- **In-App Navigation & Sign-Up UI ([`frontend/src/components/PlatformAuthCard.tsx`](../../frontend/src/components/PlatformAuthCard.tsx), [`frontend/src/components/SettingsView.tsx`](../../frontend/src/components/SettingsView.tsx))**: Replaces cross-tab unauthenticated `/v1/cms/sites/:slug/admin` links and full-reload inbox links with React Router navigation to `/admin/:appId` and `/inbox/:appId`, and adds Sign Up, Sign In, and Scoped Token issuance/revocation UI under `/settings#account`.

---

## 2. Ten-Stage Journey Evaluation Results (`npm run test:journey`)

Evaluated cleanly by [`bin/e2e-journey-eval.mjs`](../../bin/e2e-journey-eval.mjs) and [`bin/e2e-journey-stages.mjs`](../../bin/e2e-journey-stages.mjs) following the method in [Workflow 06](../../workflows/06-END-TO-END-JOURNEY-TEST-AND-EVALUATION-PLAN.md):

| Stage | Journey Segment | Assertions | Duration | Status |
| :---: | :--- | :---: | :---: | :---: |
| **01** | Landing & Live API Connection (`/`, `/settings#account`) | 4 | 475 ms | PASS |
| **02** | Self-Service Sign-Up, RBAC Tokens, Audit & Tenant Isolation | 10 | 961 ms | PASS |
| **03** | Shards, Workload Pools & Pro Tier Quotas (`/shards`, `/v1/quotas`) | 6 | 236 ms | PASS |
| **04** | Studio Live SSE Inference, Compression & CAS (`/studio`, `/ledger`) | 7 | 540 ms | PASS |
| **05** | CMS Authoring, Arabic RTL Localization & Publishing (`dir="rtl"`) | 6 | 1147 ms | PASS |
| **06** | Discovery Feeds, Link-in-Bio, QR SVG (`304`), vCard & Analytics | 12 | 75 ms | PASS |
| **07** | Live Messenger Chat, Owner Inbox, Internal Notes & CSAT (`5`) | 9 | 385 ms | PASS |
| **08** | Enterprise Admin Panel, RBAC Directory & Commission 18 Integrity (`301`) | 8 | 930 ms | PASS |
| **09** | Storefront Guest Cart Merge, Promo, Signed Webhook, Fulfillment, Email & Return (`#btn-email-track-link`, `Send Status Email`) | 11 | 2,082 ms | PASS |
| **10** | Cold-Restart Full-State Durability (`SIGTERM` + `--data-dir` reload) | 8 | 535 ms | PASS |

Total harness runtime measured **9,903 ms** across **10/10 stages (81 assertions)** with **0 uncaught Chromium `pageerror` exceptions**.

---

## 3. Related Test Suites

- [`tests/platform_mods/platform_auth_journey.rs`](../../tests/platform_mods/platform_auth_journey.rs): Integration tests for self-service signup/login validation, all 6 RBAC roles, privilege-escalation blocks, revocation/logout, cross-tenant isolation, and cold-restart persistence.
- [`frontend/tests/platform-auth-and-urls.test.ts`](../../frontend/tests/platform-auth-and-urls.test.ts): Node unit tests for `site-urls.ts` and `platform-auth-client.ts` HTTP/error contracts.
- [`bin/local-test.mjs`](../../bin/local-test.mjs): Local API + Worker E2E suite including `runPlatformAuthSuite` and post-restart account login checks.
