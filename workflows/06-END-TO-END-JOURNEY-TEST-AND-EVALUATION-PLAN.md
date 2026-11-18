<!-- [LAYER: CORE] -->
# 06 — End-to-End User Journey Test & Evaluation Plan

This workflow defines the targeted full-stack end-to-end verification and evaluation protocol for **GALXAI (HEAV3NS Federated Inference Fabric)**. It tests the complete lifecycle across a live Rust `galxai serve --local` backend, a real built Vite React SPA (`vite preview`), SSR storefront surfaces, loopback OpenAI-compatible SSE streaming, headless Chromium automation, and cold-restart persistence.

---

## 1. Test Personas & Privilege Boundaries

1. **Unauthenticated Discovery Visitor**: Exercises landing page rendering (`/`), navigation to account creation (`/settings#account`), and fail-closed `401 Unauthorized` protection on `/v1/shards` and `/v1/auth/me`.
2. **Primary Tenant Owner (`tenant_owner`)**: Self-registers via `POST /v1/auth/signup` (`pro` plan), logs in via `POST /v1/auth/login`, manages shards, workload pools, Studio CMS apps, live SSE runs, scoped API tokens, Owner Inbox, and Enterprise Admin SSO (`/admin/:appId`).
3. **Scoped RBAC Service Personas**:
   - `auditor_readonly`: Read-only access to infrastructure and `/v1/auth/audit`; write probes (`POST /v1/shards`, `POST /v1/cas`) must return `403 Forbidden` and emit `"outcome": "denied"` audit records.
   - `inference_developer`, `platform_operator`, `security_admin`, and `service_worker`: Verified in [`tests/platform_mods/platform_auth_journey.rs`](../tests/platform_mods/platform_auth_journey.rs) against least-privilege route guards and escalation blocks (e.g., `security_admin` cannot mint `tenant_owner`).
4. **Foreign Tenant (`Tenant B`)**: Independently signed-up tenant verifying complete isolation across shards, CAS blobs, CMS apps, and Inbox threads before and after cold restart.
5. **Public Visitor & Storefront Customer (`cusr_`)**: Exercises guest catalog browsing, guest cart persistence (`x-cart-token`), public `"Customer Sign Up"` (`merge_guest_cart`), promo discount checkout, live Messenger chat (`vis_`), CSAT rating, and internal-note redaction.

---

## 2. Ten-Stage End-to-End Evaluation Protocol (`bin/e2e-journey-eval.mjs`)

Run the browser + live-backend suite via:

```bash
npm run test:journey -- --report-json /tmp/galxai-journey-report.json
```

| Stage | Surface & Actions Verified | Key Pass / Fail Invariants |
| :---: | :--- | :--- |
| **01** | Landing (`/`) → `/settings#account` → Live Mode connection check | Hero renders; `"Sign Up"` navigates to `#account`; `Connection Mode` + `API Base URL` persist cleanly |
| **02** | Self-service sign-up, `gx_tok_` storage, `auditor_readonly` mint & revoke, Tenant B signup | `201` session; `403` write block + `"denied"` in `/v1/auth/audit`; `401` after `Revoke`; Tenant B created |
| **03** | `/shards` UI modal + loopback OpenAI shard + pool + `GET /v1/quotas` | Shards and pool render in `/shards`; `/v1/quotas` reports `"pro"` tier and `active_shards >= 2` |
| **04** | `/studio` live SSE run → `/v1/runs/:id/manifest` + `/v1/usage`; `/ledger` Compress + Store CAS | Streamed run reaches `Succeeded`/`Delivered`; manifest SHA-256 present; compression and CAS store succeed |
| **05** | CMS `/workspace/:appId?tab=cms` Arabic (`ar`) localization + Publish (`e2e-flagship-*`) | `"Open Local Preview"` resolves cross-origin `http://127.0.0.1:<apiPort>`; `?lang=ar` emits `dir="rtl"` |
| **06** | `/feed.json`, `/sitemap.xml`, `/robots.txt`, `/atom.xml`, `/rss.xml`, `/llms.txt`, `/bio`, `/qr.svg`, `/contact.vcf`, `/go/:id?via=qr`, `/analytics/:appId` | All syndication endpoints return `200`; `/qr.svg` emits SVG + `ETag` (`If-None-Match` -> `304`); `/go/:id` returns `302` |
| **07** | Public chat post → `/inbox/:appId` AI Draft → Private Internal Note → Public Reply → Resolve → CSAT `5` | Visitor thread redacts private internal note; resolved thread accepts CSAT `5` |
| **08** | `/admin/:appId` Owner SSO → Create Product (`GX-PRO-01`) + Promo (`JOURNEY10`) → Inspect Drawer Slug (`301`) + Offer Simulator → Users & RBAC | Old slug `/galaxy-pro-v1` resolves via HTTP `301` to `/galaxy-pro-v2`; Offer Simulator reports `Eligible` |
| **09** | SSR `/portal` guest `+ Cart` → `"Customer Sign Up"` merge → Promo → Checkout → Signed Stripe Webhook → Fulfill → Approve + Refund → Tenant B check | Unsigned webhook returns `401`; valid HMAC `Stripe-Signature` captures (`200`); `Ship & Fulfill` + `Approve + Refund` complete; Tenant B sees `0` apps |
| **10** | `SIGTERM` `galxai serve --local` and restart on same `--data-dir` and bind port | Owner login (`200`), owner bearer (`200`), revoked token (`401`), preview (`200`), CSAT=5 thread, fulfilled order/shipment, and Tenant B isolation all survive cold restart |

All 10 stages must pass with **0 uncaught Chromium `pageerror` exceptions**.

---

## 3. Companion Verification Tiers

1. **Rust Auth/RBAC & Isolation Integration Suite**: `cargo test --test platform_auth_journey` (`POST /v1/auth/signup`, validation `400`, duplicate `409`, bad login `401`, all 6 RBAC roles, revocation/logout `401`, cross-tenant isolation, and cold-restart reopen).
2. **Frontend URL & Auth Client Tests**: `npm run verify:frontend` (typecheck, `frontend/tests/platform-auth-and-urls.test.ts` + 41 existing unit tests, and `vite build`).
3. **Local Mock + Micro + Cold-Restart API Suite**: `npm run test:local` (`bin/local-test.mjs`, including `runPlatformAuthSuite` and post-restart login checks; pass `--with-worker` when exercising local Wrangler + D1 migrations).
4. **Full Repository Gate**: `npm run verify` (`cargo fmt`, `cargo test`, strict `clippy`, strict `joy-check`, `docs:check`, and `joy-trinity selftest`).
