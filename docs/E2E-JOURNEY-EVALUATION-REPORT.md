<!-- [LAYER: UI] -->
# GALXAI End-to-End User Journey Test & Evaluation Report

> **Scope note:** All results below were measured locally against real `galxai serve --local`, built `vite preview` React assets, headless Chromium via Playwright, SSR storefront/portal pages, and a loopback OpenAI-compatible SSE server. External Cloudflare production deployment and third-party provider network behavior are outside this local verification scope.

---

## 1. Critical End-to-End Flow Gaps Found & Remediated

1. **Missing Self-Service Sign-Up, Login, Scoped Tokens & Route RBAC**:
   - Implemented self-service workspace signup, password login, logout, principal introspection, role listing, scoped token minting/revocation, and audit trails (`/v1/auth/{signup,login,logout,me,roles,tokens,tokens/revoke,audit}`) across [`src/domain/auth/mod.rs`](../src/domain/auth/mod.rs), [`src/core/auth.rs`](../src/core/auth.rs), [`src/infrastructure/ledger_auth.rs`](../src/infrastructure/ledger_auth.rs), and [`src/ui/auth_api.rs`](../src/ui/auth_api.rs) (plus [`worker_auth_routes.ts`](../cloudflare/src/worker_auth_routes.ts) and [`0006_account_password_auth.sql`](../cloudflare/migrations/0006_account_password_auth.sql)).
   - Enforced 6 canonical RBAC roles (`tenant_owner`, `security_admin`, `platform_operator`, `inference_developer`, `auditor_readonly`, `service_worker`) via `rbac_middleware`, while preserving `is_public_cms_route` and `x-portal-token` storefront/portal boundaries.
   - Added in-app Sign Up CTA in [`LandingView.tsx`](../frontend/src/components/LandingView.tsx) and full account creation, sign-in, and scoped token management UI in [`PlatformAuthCard.tsx`](../frontend/src/components/PlatformAuthCard.tsx) inside [`SettingsView.tsx`](../frontend/src/components/SettingsView.tsx).
2. **Cross-Origin SSR Link Failures (`:4173` vs `:8080`)**:
   - Added [`site-urls.ts`](../frontend/src/lib/site-urls.ts) (`resolveBackendPath`, `resolveBackendOrigin`) so Studio preview, Link-in-Bio, QR SVG, vCard, portal, and feed links target the active backend origin across preview/dev ports.
3. **Broken Admin New-Tab Links & Inbox Full Reloads**:
   - Converted `/v1/cms/sites/:slug/admin` and `/inbox/` links in Studio headers and dialogs to React Router SPA navigation (`/admin/:appId`, `/inbox/:appId`).
4. **Loopback CORS Blocking Built UI Origins**:
   - Updated [`src/ui/auth_api.rs`](../src/ui/auth_api.rs) (`GALXAI_LOCAL=1`) and [`worker.ts`](../cloudflare/src/worker.ts) (`LOCAL_CONTAINER_URL`) to allow local loopback HTTP origins safely without host-suffix spoofing.

---

## 2. Ten-Stage Full-Stack Scorecard (`npm run test:journey`)

| Stage | Journey Segment | Assertions | Duration | Status |
| :---: | :--- | :---: | :---: | :---: |
| **01** | Landing & Live API Connection | 4 | 475 ms | PASS |
| **02** | Self-Service Sign-Up, RBAC Tokens, Audit & Tenant Isolation | 10 | 961 ms | PASS |
| **03** | Shards, Workload Pools & Pro Tier Quotas | 6 | 236 ms | PASS |
| **04** | Studio Live SSE Inference, Compression & CAS | 7 | 540 ms | PASS |
| **05** | CMS Authoring, Arabic RTL Localization & Publishing | 6 | 1147 ms | PASS |
| **06** | Discovery Feeds, Link-in-Bio, QR SVG (`304`), vCard & Analytics | 12 | 75 ms | PASS |
| **07** | Live Messenger Chat, Owner Inbox, Internal Notes & CSAT | 9 | 385 ms | PASS |
| **08** | Enterprise Admin Panel, RBAC Directory & Commission 18 Integrity | 8 | 930 ms | PASS |
| **09** | Storefront Guest Cart Merge, Promo, Signed Webhook, Fulfillment & Return | 11 | 981 ms | PASS |
| **10** | Cold-Restart Full-State Durability | 8 | 586 ms | PASS |

- **Total Journey Assertions**: **81 passed, 0 failed** across **10/10 stages** in **9,421 ms** (baseline journey milestone; also re-verified at **7,926 ms** on the finalized Cycle 4 tree) with **0 uncaught browser `pageerror` exceptions**.
- **Harness Files**: [`e2e-journey-eval.mjs`](../bin/e2e-journey-eval.mjs) and [`e2e-journey-stages.mjs`](../bin/e2e-journey-stages.mjs), documented in [`06-END-TO-END-JOURNEY-TEST-AND-EVALUATION-PLAN.md`](../workflows/06-END-TO-END-JOURNEY-TEST-AND-EVALUATION-PLAN.md) and [`10-end-to-end-user-journey-evaluation.md`](knowledgebase/10-end-to-end-user-journey-evaluation.md).

---

## 3. Full-Stack Verification Summary (E2E Journey Milestone)

Snapshot captured at the E2E Journey milestone (for the current finalized tree results, see [Zenith Cycle 4 Engineering Report](ZENITH-CYCLE4-ENGINEERING-REPORT.md) and [Validation Report](../VALIDATION_REPORT.md)):

- `npm run verify`: Passed (`cargo fmt --all -- --check`, **254** GALXAI Rust tests across 34 integration binaries + 2 unit targets with 0 failed, strict `clippy -D warnings` 0 warnings, `joy-check --theme strict` 588 files / 0 blocking violations / `CyclePenalty=0` / Grade A+ 97%, `docs:check` 42 required docs / 169 Markdown files, Portable Trinity 9/9 checks).
- `./frontend/node_modules/.bin/tsc -p cloudflare/tsconfig.json --noEmit`: Passed (0 errors).
- `npm run verify:frontend`: Passed (`tsc --noEmit`, **43 passed / 0 failed** unit tests including [`platform-auth-and-urls.test.ts`](../frontend/tests/platform-auth-and-urls.test.ts), `vite build`).
- `npm run verify:press && (cd HEAV3NS-MICRO && cargo test)`: Passed (`81` `HEAV3NS-PRESS` tests + `129` `HEAV3NS-MICRO` tests, 0 failed).
- `node frontend/tests/browser-e2e.mjs`: Passed.
- `npm run test:local`: Passed (`mock`, `heav3ns-micro+persistence`, and `restart-recovery` including platform account re-login).
- `npm run test:journey`: Passed (**10/10 stages**, 81 assertions, 0 browser errors).
