<!-- [LAYER: UI] -->
# The Zenith UX Commission — Order, Checkout, Cart, Tracking & Admin Flows

## A. Executive UX Assessment

Before this commission, GALXAI's storefront commerce flows (`HEAV3NS-PRESS` / `HEAV3NS-MICRO` SSR `/preview`, SSR `/portal`, generated React+TS CMS apps, and Studio `/admin/:appId`) exhibited high drop-off friction and structural dead ends once a shopper added an item to their cart:

- **No URL-Addressable Order Confirmation or Status Destination**: Submitting checkout only displayed a transient status string while clearing the cart inline, leaving guests and signed-in customers without a bookmarkable receipt/status route or fulfillment progress view.
- **Hidden & Unstructured Tracking / Recent Orders**: Customers could not look up an order by Order ID and receipt email, had no 5-stage fulfillment stepper or live carrier scan timeline (`CmsShipmentEvent`), and lacked a 1-click **Buy Again** path back into the active cart.
- **Single-Step Ambiguous Checkout & Race Hazards**: Shipping speed (`shipping_cents`), optional street destination (`shipping_address`), payment method (`payment_method`), and pre-purchase 8.25% tax estimates were absent from the checkout pane, while switching auth tabs (`Customer Sign Up`) during SSR `/portal` guest sessions left guest `#cart-items` mounted in the DOM alongside the auth form, racing server-side `merge_guest_cart`.
- **Fragmented Operator Triage in Studio `/admin/:appId`**: Orders in `CmsAdminCommerceView` were listed in a dense table without KPI bottleneck summaries, `Needs Action` filtering, URL deep-linking (`?tab=orders&order=<id>`), live carrier scan event posting, or clickable Order ID cross-links from Returns and Tickets.

This commission resolves these structural gaps cohesively across **Domain -> Infrastructure -> REST API -> SSR `/preview` + `/portal` -> Generated React+TS SPA -> Studio Admin Console**, backed by unit, integration, security, and Chromium full-stack verification.

---

## B. User & Workflow Analysis

| User Role | Primary Job-to-be-Done | Before (Friction) | After (Redesigned Workflow) |
| :--- | :--- | :--- | :--- |
| **Guest Storefront Shopper** | Discover catalog, manage cart across pages, check out with transparent pricing, and track order safely without forced registration | No `Shop` / `Track Order` links on `/preview`; no shipping speed/address/tax breakdown; no guest status URL or lookup | Topbar & footer links to `?view=shop\|cart\|track`; optional express vs. full delivery checkout; automatic transition to `?view=order&order_id=...&order_token=...`; saved local Recent Orders; guest lookup verified via email or `otk_<uuid>` |
| **Registering Customer** | Fill cart as guest, create an account without losing items, and finish checkout cleanly | Guest cart DOM remained mounted on the Sign Up tab, enabling premature `#btn-checkout-cart` clicks racing `merge_guest_cart` | Selecting `Customer Sign Up` / submitting focuses the auth flow, unmounts stale guest DOM, awaits atomic server `merge_guest_cart`, then mounts the merged authenticated customer cart |
| **Returning Customer** | Review past orders, inspect delivery scans, and reorder | Manual SKU re-hunting across catalog cards | Dedicated `?view=orders` / `#/orders` view with filter, direct `View Status & Track` links, and 1-click `Buy Again` (`POST .../ops/orders/:order_id/reorder`) |
| **Staff Admin / Fulfillment Operator** | Identify uncaptured/unfulfilled orders, capture payment, dispatch shipments, and post carrier scans | Separate tabs and raw manual payloads; no live shipment event composer or Return/Ticket -> Order jumps | 4-card Order KPI bar (`Total Orders`, `Awaiting Capture`, `Ready to Fulfill`, `Delivered Shipments`), `Needs Action` filter, `OrderLifecycleDrawer` (`?tab=orders&order=<id>`), live `Post Tracking Update`, and clickable Order IDs |

---

## C. Navigation & Information Architecture Improvements

1. **Static SSR Storefront (`/v1/cms/sites/:slug/preview` & custom hosts)**:
   - [`src/ui/cms_renderer.rs`](../src/ui/cms_renderer.rs) and [`src/ui/cms_nav.rs`](../src/ui/cms_nav.rs) surface sticky topbar commerce links (`Shop`, `Cart`, `Track Order`), hero commerce actions, and a `Commerce & Orders` footer column targeting `?view=shop`, `?view=cart`, `?view=track`, and `?view=orders` while maintaining **zero `<script>` tags** on static preview HTML.
2. **SSR Interactive Portal (`/v1/cms/sites/:slug/portal`)**:
   - [`src/ui/cms_portal_orders.rs`](../src/ui/cms_portal_orders.rs) introduces `readUrlParams`, `syncUrlView`, `navigateView`, and `popstate` synchronization across `?view=shop|cart|checkout|order|orders|track|account` plus `&order_id=&order_token=` deep links and a persistent `renderCommerceNavBar` sub-nav showing live `Cart (N)` and `Recent Orders (N)` counts.
3. **Generated React+TS Storefront SPA**:
   - [`frontend/src/lib/cms-order-views-source.ts`](../frontend/src/lib/cms-order-views-source.ts), `cms-portal-source.ts`, `cms-app-chrome.ts`, and `cms-app-source.ts` route cleanly across `#/shop`, `#/cart`, `#/checkout`, `#/orders`, `#/orders/<orderId>?token=...`, `#/track`, and `#/portal`, pairing a compact wrapping header (`Cart (N)`, `Portal`, desktop `Shop`/`Track`, mobile drawer commerce pills) with a keyboard-dismissible (`Escape`) `QuickCartDrawer`.
4. **GALXAI Studio & Admin Console (`/admin/:appId`)**:
   - `WorkspaceSubHeader.tsx`, `CommandPalette.tsx` (`⌘K`), `CmsAdminPanel.tsx`, [`CmsAdminCommerceView.tsx`](../frontend/src/components/workspace/CmsAdminCommerceView.tsx), and [`CmsAdminSupportView.tsx`](../frontend/src/components/workspace/CmsAdminSupportView.tsx) link `Shop Portal` and `Track Order` directly, persist `?tab=orders&order=<id>` in the URL, and make Order IDs in Returns and Tickets clickable to open [`OrderLifecycleDrawer.tsx`](../frontend/src/components/workspace/OrderLifecycleDrawer.tsx).

---

## D. Screen & Workflow Redesigns

1. **Structured Checkout Ledger (`cms_portal_cart.rs`, `cms-order-views-source.ts`)**:
   - Two-column responsive `.checkout-grid` separating **1. Delivery & Address (Optional for Express)** (`Standard Ground` `\$0.00` vs. `Express Priority Air` `\$12.00`, street, city, postal, country) from **2. Payment & Order Ledger** (`Credit / Debit Card`, `Express Digital Wallet`, `Enterprise Invoice (Net-30)` and transparent line items: `Subtotal`, `Promo Discount`, `Shipping`, `Estimated Tax (8.25%)` matching server `(taxable * 825 + 5000) / 10000`, and `Estimated Total`).
   - Submitting checkout (`#btn-checkout-cart`) persists the confirmed order to browser `localStorage` (`RECENT_ORDERS_KEY`), issues/stores the order's `tracking_token`, transitions cleanly to the URL-synchronized Order Status view (`?view=order&order_id=...`), and keeps the server's `CmsOrder` authoritative.
2. **Dedicated Order Confirmation, Status Stepper & Carrier Timeline (`part7.rs`, `cms_portal_orders.rs`, `cms-order-views-source.ts`)**:
   - [`src/domain/cms/ops_commerce/part7.rs`](../src/domain/cms/ops_commerce/part7.rs) computes `PublicOrderStatusView` and 5-stage `build_order_lifecycle_steps` (`Order Placed` -> `Payment Captured` -> `Packing & Fulfillment` -> `In Transit` -> `Delivered`, plus issue states for cancellations/refunds/exceptions).
   - Shipments render carrier tracking numbers, status pills, and reverse-chronological `CmsShipmentEvent` scan histories, paired with `Refresh Status`, `Buy Again`, `Copy Status Link`, and `Continue Shopping` controls.
3. **Guest Order Lookup & Anti-Enumeration Security (`cms_ops_order_tracking.rs`)**:
   - [`src/infrastructure/cms_ops_order_tracking.rs`](../src/infrastructure/cms_ops_order_tracking.rs) authenticates viewers via staff `OrdersRead` permission, matching signed-in customer `user_id`/`customer_id`, matching active session `x-cart-token`, unguessable `otk_<uuid>` `tracking_token`, or verified checkout email (explicitly excluding `@guest.local` internal placeholder addresses).
   - Mismatched credentials return the same uniform `404` (`order not found or verification details did not match`) as nonexistent IDs, and unprivileged responses mask customer email (`mask_customer_email`) and redact street lines (`summarize_shipping_destination`).
4. **Studio Admin Order Inspector (`OrderLifecycleDrawer.tsx`)**:
   - Operators inspect all 5 lifecycle steps, full ledger totals, destination/payment metadata, and shipment scans inside [`OrderLifecycleDrawer.tsx`](../frontend/src/components/workspace/OrderLifecycleDrawer.tsx), trigger `Capture Payment`, `Ship & Fulfill`, `Full Refund` / `Cancel Order` (`ConfirmButton`), append carrier scan updates (`In Transit`, `Out for Delivery`, `Delivered`, `Delivery Exception`) via `recordShipmentScanEvent` (auto-generating idempotent `shpev_<uuid>`), and jump directly to the Customer Status Page.

---

## E. Design System, Components & Pattern Citations

- **Shopify Checkout & Shop App Order Status Patterns** ([Shopify Checkout Docs](https://shopify.dev/docs/apps/build/checkout)): Adopted URL-addressable thank-you/status pages, non-blocking express shipping vs. full address progressive disclosure, live carrier milestone timelines, and `Buy Again` reorder affordances.
- **Stripe Checkout Transparent Ledger** ([Stripe Checkout Docs](https://docs.stripe.com/payments/checkout)): Aligned pre-checkout subtotal, promo discount, shipping, estimated tax, and net total summary ledger identically between client preview and server Rust settlement.
- **OWASP Anti-Enumeration & Direct Object Reference Defense** ([OWASP IDOR Prevention](https://cheatsheetseries.owasp.org/cheatsheets/Insecure_Direct_Object_Reference_Prevention_Cheat_Sheet.html)): Replaced sequential/discoverable lookups with `otk_<uuid>` capability tokens, email verification excluding synthetic `@guest.local` emails, and uniform `404` responses.
- **W3C WAI-ARIA APG & WCAG 2.2 AA** ([WAI-ARIA APG](https://www.w3.org/WAI/ARIA/apg/)): Semantic `<ol>` stepper landmarks, `role="status"` (`aria-live="polite"`), `role="alert"` banners, `aria-current="page"` navigation pills, `:focus-visible` outlines, `Escape` drawer dismissal, and reduced-motion media guards.

---

## F. Accessibility & Responsiveness

- **Mobile `390x844` Zero-Overflow Verification**: Added wrapping flex headers on generated SPA chromes, `.table-wrap` scroll containers, `min-width: 0` grid tracks, and `.card, #order-status-panel { overflow-wrap: anywhere; }` in [`cms_portal_orders.rs`](../src/ui/cms_portal_orders.rs) so 36-character `ord_<32hex>` IDs and status badges wrap without horizontal scroll.
- **Verified in Real Chromium at `390x844`**: Both `/preview` navigation and `/portal?view=track` + `Buy Again` asserted `scrollWidth - innerWidth <= 1` (`0` overflow, `0` page errors) in [`bin/e2e-journey-stages.mjs`](../bin/e2e-journey-stages.mjs), alongside `frontend/tests/browser-e2e.mjs` checking desktop and `< md` mobile preview viewports.

---

## G. Implementation Summary (Joyzoned 5-Layer Architecture)

| Zone | Files Added / Modified |
| :--- | :--- |
| **`DOMAIN`** | [`src/domain/cms/ops_commerce/part5.rs`](../src/domain/cms/ops_commerce/part5.rs), [`src/domain/cms/ops_commerce/part7.rs`](../src/domain/cms/ops_commerce/part7.rs), [`src/domain/cms/ops_commerce/part8.rs`](../src/domain/cms/ops_commerce/part8.rs), `src/domain/cms/ops_commerce/mod.rs`, [`src/domain/cms/ops_support/part4.rs`](../src/domain/cms/ops_support/part4.rs), [`src/domain/cms/ops_commands/part10.rs`](../src/domain/cms/ops_commands/part10.rs), [`src/domain/interfaces/cms_ops_bridge.rs`](../src/domain/interfaces/cms_ops_bridge.rs), `src/domain/interfaces/mod.rs` |
| **`INFRASTRUCTURE` (Rust)** | [`src/infrastructure/cloudflare_email.rs`](../src/infrastructure/cloudflare_email.rs), [`src/infrastructure/cms_ops_email.rs`](../src/infrastructure/cms_ops_email.rs), [`src/infrastructure/cms_ops_order_tracking.rs`](../src/infrastructure/cms_ops_order_tracking.rs), [`src/infrastructure/cms_ops_commerce.rs`](../src/infrastructure/cms_ops_commerce.rs), [`src/infrastructure/cms_ops_enterprise.rs`](../src/infrastructure/cms_ops_enterprise.rs), `src/infrastructure/cms_ops_fulfillment.rs`, `src/infrastructure/cms_ops_settlement.rs`, `src/infrastructure/cms_ops.rs`, `src/infrastructure/cms_ops_bridge.rs`, `src/infrastructure/mod.rs` |
| **`INFRASTRUCTURE` (Cloudflare Worker & D1)** | [`cloudflare/migrations/0007_edge_commerce_and_email.sql`](../cloudflare/migrations/0007_edge_commerce_and_email.sql), [`cloudflare/src/worker_commerce.ts`](../cloudflare/src/worker_commerce.ts), [`cloudflare/src/worker_email.ts`](../cloudflare/src/worker_email.ts), [`cloudflare/src/worker.ts`](../cloudflare/src/worker.ts), `cloudflare/src/worker_auth.ts`, `cloudflare/src/workers.d.ts`, `cloudflare/wrangler.toml`, `cloudflare/wrangler.local.toml`, [`cloudflare/tests/worker-commerce-email.test.mjs`](../cloudflare/tests/worker-commerce-email.test.mjs), `.github/workflows/ci.yml` |
| **`CORE`** | `src/lib.rs` (wires `CloudflareEmailClient` and `CloudflareD1Client` mirror into `CmsOpsStore`) |
| **`UI` (Rust)** | [`src/ui/cms_ops_c17_api.rs`](../src/ui/cms_ops_c17_api.rs), `src/ui/cms_ops_api.rs`, `src/ui/cms_renderer.rs`, `src/ui/cms_nav.rs`, [`src/ui/cms_portal_cart.rs`](../src/ui/cms_portal_cart.rs), [`src/ui/cms_portal_orders.rs`](../src/ui/cms_portal_orders.rs), [`src/ui/cms_portal_renderer.rs`](../src/ui/cms_portal_renderer.rs), `src/ui/mod.rs` |
| **`UI` (Frontend)** | [`frontend/src/lib/cms-cart-sync-source.ts`](../frontend/src/lib/cms-cart-sync-source.ts), [`frontend/src/lib/cms-order-views-source.ts`](../frontend/src/lib/cms-order-views-source.ts), `cms-portal-source.ts`, `cms-app-chrome.ts`, `cms-app-source.ts`, [`admin-order-ops.ts`](../frontend/src/lib/admin-order-ops.ts), `admin-ops-client.ts`, [`OrderLifecycleDrawer.tsx`](../frontend/src/components/workspace/OrderLifecycleDrawer.tsx), [`CmsAdminCommerceView.tsx`](../frontend/src/components/workspace/CmsAdminCommerceView.tsx), [`CmsAdminSupportView.tsx`](../frontend/src/components/workspace/CmsAdminSupportView.tsx), `CmsAdminPanel.tsx`, `WorkspaceSubHeader.tsx`, `CommandPalette.tsx` |
| **`UI` (Tests & Docs)** | [`tests/cms_mods/cms_cloudflare_email_and_sync.rs`](../tests/cms_mods/cms_cloudflare_email_and_sync.rs), [`tests/cms_mods/cms_order_ux_flows.rs`](../tests/cms_mods/cms_order_ux_flows.rs), [`frontend/tests/order-ux-routing.test.ts`](../frontend/tests/order-ux-routing.test.ts), [`bin/e2e-journey-stages.mjs`](../bin/e2e-journey-stages.mjs), [`docs/CLOUDFLARE_NATIVE_ARCHITECTURE.md`](CLOUDFLARE_NATIVE_ARCHITECTURE.md), [`docs/knowledgebase/04-api-reference-and-delivery-modes.md`](knowledgebase/04-api-reference-and-delivery-modes.md), [`docs/knowledgebase/09-cms-admin-panel-rbac-auth-and-enterprise-ops.md`](knowledgebase/09-cms-admin-panel-rbac-auth-and-enterprise-ops.md), `docs/knowledgebase/README.md`, `docs/PROJECT_MAP.md`, `docs/CODE_TO_DOC_MAP.md`, `VALIDATION_REPORT.md`, `CHANGELOG.md` |

---

## H. Verification & Quality Evidence (UX Commission Milestone)

All checks below ran at completion of the Zenith UX Commission milestone (subsequently superseded on the finalized tree by [Zenith Cycle 4](ZENITH-CYCLE4-ENGINEERING-REPORT.md) and [VALIDATION_REPORT.md](../VALIDATION_REPORT.md)):

| Check / Suite | Command | Outcome & Exact Scope |
| :--- | :--- | :--- |
| Full CI Gate | `npm run verify` | **PASS** — runs `cargo fmt --all -- --check`, `cargo test`, `clippy`, `joy-check`, `docs:check`, and `joy-trinity selftest` (exit 0) |
| GALXAI Rust Suite | `cargo test` (inside `npm run verify`) | **258 passed, 0 failed, 0 ignored** across 2 unit targets (`30` lib + `3` bin = `33`) and `36` integration/acceptance binaries (`225` tests, incl. [`cms_cloudflare_email_and_sync.rs`](../tests/cms_mods/cms_cloudflare_email_and_sync.rs) and [`cms_order_ux_flows.rs`](../tests/cms_mods/cms_order_ux_flows.rs)) |
| Rust Linting | `cargo clippy --all-targets --all-features -- -D warnings` | **PASS (0 warnings)** |
| Architectural Audit | `node bin/joy-check.mjs . --theme strict` | **PASS (Grade A+ — 97% SOVEREIGN)** — `606` files, `1,125` edges (`DOMAIN=125`, `CORE=70`, `INFRA=65`, `PLUMBING=7`, `UI=339`), `Stability Index 100%`, `Entropy 0.0006`, `CyclePenalty=0`, `0` blocking violations |
| Documentation Check | `npm run docs:check` | **PASS** — `42` required docs, `169` Markdown files, `12` tagged config/script files, links, taxonomies, and CI wiring verified |
| Portable Trinity | `node bin/joy-trinity.mjs selftest` | **PASS** — all `9` checks `true` on Node `v26.8.1` |
| Cloudflare Worker & Edge D1/KV/Email Tests | `npm run verify:worker` | **PASS** — `tsc -p cloudflare/tsconfig.json --noEmit` (0 errors) + [`worker-commerce-email.test.mjs`](../cloudflare/tests/worker-commerce-email.test.mjs) (`1 passed, 0 failed` against mocked `D1`/`KV`/`EMAIL`/`GALXAI_CONTAINER`) |
| 10-Stage Full-Stack Journey E2E | `npm run test:journey` | **10/10 STAGES PASSED** (`81` assertions, `0` browser page errors in `9903ms`), including mobile `390x844` preview/tracking, `#btn-email-track-link` magic tracking request, Studio `OrderLifecycleDrawer` carrier scan + `"Send Status Email"`, `?view=track`, `Buy Again`, return refund, and cold restart |
| Frontend Suite & Build | `npm run verify:frontend` | **45/45 Node TS tests passed** (`3993.57ms`), `tsc --noEmit` 0 errors, `tsc -b && vite build` (`1.49s`) |
| Browser Studio + SPA E2E | `node frontend/tests/browser-e2e.mjs` | **PASS** (`desktop, mobile < md, File.text()+image, Visual Edit, dialogs, Code Wrap, and live SSE`) |
| Companion Crates | `npm run verify:press && (cd HEAV3NS-MICRO && cargo test)` | **PASS** — `HEAV3NS-PRESS`: `81 passed` (`46` unit + `35` integration across 4 binaries); `HEAV3NS-MICRO`: `129 passed` |
| SQLite Local Persistence E2E | `npm run test:local` | **PASS** — `local-test:mock`, `local-test:heav3ns-micro+persistence`, and `restart-recovery` |

---

## I. Resolved Cloudflare Services & Cloudflare Email Service Beta Integration

1. **Client Cart Continuity + Authoritative Server Sync (`POST .../ops/cart/sync`) & Workers KV/D1 Cart Caching**:
   - Storefronts keep `localStorage` as a fault-tolerant backup (`galxai_cart_backup_<slug>`) and synchronize via `POST /v1/cms/sites/:slug/ops/cart/sync` (`if_empty` / `merge`) whenever an active server cart is empty so pricing, promotions, offers (`ResolvedOffer`), and stock reservations remain strictly server-authoritative while preventing lost browser carts (`cms-cart-sync-source.ts`, `cms_portal_cart.rs`, `cms_ops_email.rs`).
   - [`worker_commerce.ts`](../cloudflare/src/worker_commerce.ts) caches carts in **Cloudflare Workers KV** (`TOKEN_CACHE`, `HIT-KV`) + **Cloudflare D1** (`cms_edge_carts`, `HIT-D1` / `WRITE-THROUGH`).
2. **Frictionless ID-Only Lookup Without IDOR / Enumeration (`POST .../ops/orders/:order_id/request-link`)**:
   - Unauthenticated `GET .../ops/orders/:order_id/tracking` continues to fail closed with uniform `404`. Storefront users who remember only their `Order ID` click **"Email Me Tracking Link"** (`#btn-email-track-link` on SSR `?view=track`, `"Email Tracking Link"` in generated SPA `#/track`), returning uniform `202 Accepted` while dispatching the unguessable `otk_<uuid>` magic tracking URL strictly to the verified checkout email via **Cloudflare Email Service**.
3. **Edge-Local Cloudflare D1 Order Caching & Authorized Reorder Guards**:
   - [`0007_edge_commerce_and_email.sql`](../cloudflare/migrations/0007_edge_commerce_and_email.sql) creates `cms_order_tracking_cache`, `cms_edge_carts`, and `cms_email_messages`.
   - `worker_commerce.ts` serves verified tracking queries from D1 (`HIT-D1`, selecting `owner_view_json` vs. masked `public_view_json`), rejects unverified requests at the edge (`404 REJECT-D1`), pre-guards `POST .../reorder` before forwarding and writing through to KV/D1, handles cached `request-link` at the edge when `env.EMAIL` is bound (`202 HIT-D1`), and preserves coherence when `CmsOpsStore` mirrors directly via `CloudflareD1Client` (`x-galxai-d1-synced: 1`).
4. **Cloudflare Email Service Beta (Outbound Transactional + Inbound MIME Ticket & Auto-Reply)**:
   - [`CloudflareEmailClient`](../src/infrastructure/cloudflare_email.rs) dispatches via Cloudflare Email Sending REST API (`POST /accounts/{account_id}/email/sending/send`) or Worker `[[send_email]]` (`/internal/email/send` handled in [`worker_email.ts`](../cloudflare/src/worker_email.ts)) across order confirmation, fulfillment, carrier delivery scans, manual Studio dispatches (`"Send Status Email"` + email log inside `OrderLifecycleDrawer`), and inbound replies (`async email(message, env, ctx)` forwarding parsed MIME inquiries to `POST /internal/cms/ops/inbound-email?slug=` to create/append `CmsTicket` threads and reply with live order status).

- **Scope & Mock vs. Live Boundary**:
  - `test:journey` (10/10 Chromium + Rust stages), `browser-e2e.mjs`, `test:local`, and `cms_order_ux_flows.rs` run live against real Rust Axum servers and headless Chromium.
  - [`worker-commerce-email.test.mjs`](../cloudflare/tests/worker-commerce-email.test.mjs), [`tests/cms_mods/cms_cloudflare_email_and_sync.rs`](../tests/cms_mods/cms_cloudflare_email_and_sync.rs), and [`order-ux-routing.test.ts`](../frontend/tests/order-ux-routing.test.ts) test all edge D1/KV/Email and REST email contracts against local mock D1/KV/Email/Container/HTTP servers rather than live public SMTP/DNS infrastructure; live internet email delivery requires deploying via Wrangler with a verified Cloudflare Email Service domain.

---

## J. Final Outcome Summary

Every customer and operator touchpoint around shopping carts, checkout, order confirmation, live shipment tracking, email receipts/inbound inquiries, and edge acceleration operates cohesively across **Cloudflare Workers + D1 + Workers KV + Cloudflare Email Service Beta**, Rust domain/infrastructure/REST, static zero-script `/preview`, SSR `/portal`, generated React+TS CMS apps, and Studio `/admin/:appId`. See [Zenith Cycle 4 Engineering Report](ZENITH-CYCLE4-ENGINEERING-REPORT.md) and [Validation Report](../VALIDATION_REPORT.md) for current finalized test totals (`261` Rust tests, `48` frontend tests, `2` Worker tests).
