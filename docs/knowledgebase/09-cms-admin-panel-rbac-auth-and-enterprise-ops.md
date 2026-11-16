<!-- [LAYER: UI] -->

# KB-09: CMS Enterprise Admin Panel, Auth & RBAC (Commission 16)

Every customer-created **HEAV3NS-PRESS** / **HEAV3NS-MICRO** CMS application automatically includes multi-tenant **Customer vs. Staff RBAC Authentication**, an interactive **Site Portal** (`/v1/cms/sites/:slug/portal`), a generated React SPA **`#/portal`** view (`frontend/src/lib/cms-portal-source.ts`), and a full Studio **Enterprise Admin & RBAC Console** (`/admin/:appId`) implementing the five interconnected Commission 16 business domains.

---

## 1. Zone Ownership & Modules

| Layer | Module(s) | Responsibility |
| :--- | :--- | :--- |
| `PLUMBING` | [`src/plumbing/crypto.rs`](../../src/plumbing/crypto.rs) | Memory-hard OWASP **Argon2id** KDF (`$argon2id$v=19$m=19456,t=2,p=1$...`) with `needs_password_rehash` legacy `v1$` verification/upgrade support, `constant_time_dummy_verify` unknown-email timing protection, 256-bit `random_session_token`, and constant-time equality. |
| `DOMAIN` | [`src/domain/cms/ops_auth.rs`](../../src/domain/cms/ops_auth.rs), [`src/domain/cms/ops_commerce.rs`](../../src/domain/cms/ops_commerce.rs), [`src/domain/cms/ops_support.rs`](../../src/domain/cms/ops_support.rs), [`src/domain/cms/ops_commands.rs`](../../src/domain/cms/ops_commands.rs), [`src/domain/interfaces/mod.rs`](../../src/domain/interfaces/mod.rs) | Pure `AccountKind` (`Customer` vs `Staff`), `CmsRole`, `CmsPermission`, `permissions_for_role`, `authorize_staff`, `authorize_role_change`, bounded `normalize_reason`, strict checked commerce totals, monotonic `state_version` tracking, interconnected aggregates, `OrderStatus` FSM, customer-safe view filtering, and `ICmsBridge`/`ICmsOpsBridge` contracts (`start_coherence_subscriber`). |
| `INFRASTRUCTURE` | [`src/infrastructure/cms_ops.rs`](../../src/infrastructure/cms_ops.rs), [`src/infrastructure/cms_ops_bridge.rs`](../../src/infrastructure/cms_ops_bridge.rs), [`src/infrastructure/cms_ops_auth.rs`](../../src/infrastructure/cms_ops_auth.rs), [`src/infrastructure/cms_ops_catalog.rs`](../../src/infrastructure/cms_ops_catalog.rs), [`src/infrastructure/cms_ops_commerce.rs`](../../src/infrastructure/cms_ops_commerce.rs), [`src/infrastructure/cms_ops_service.rs`](../../src/infrastructure/cms_ops_service.rs), [`src/infrastructure/cms_coherence.rs`](../../src/infrastructure/cms_coherence.rs), [`src/infrastructure/cf_coordination.rs`](../../src/infrastructure/cf_coordination.rs), [`src/infrastructure/press_bridge.rs`](../../src/infrastructure/press_bridge.rs), [`src/infrastructure/press_bridge_coherence.rs`](../../src/infrastructure/press_bridge_coherence.rs), [`src/infrastructure/cloudflare.rs`](../../src/infrastructure/cloudflare.rs), [`src/infrastructure/r2_coherence.rs`](../../src/infrastructure/r2_coherence.rs), [`src/storage.rs`](../../src/storage.rs) | Zero-Redis Cloudflare-native production coherence (`--cloudflare`): `CmsOpsStore` and `Heav3nsPressBridge` coordinate across stateless replicas via Cloudflare `CmsCoordinationDO` SQLite (`GALXAI_CF_COORDINATION_URL` + `GALXAI_INTERNAL_SECRET`, `/internal/coordination/:ns/*`) or native Cloudflare R2 S3 conditional writes (`If-Match` / `If-None-Match: *` + R2 lease objects + ETag `get_bytes_fresh`), alongside shared-volume `.lock`/`stat()` freshness checks (`--local`) or optional self-hosted `--redis-url`, lock-free `Arc<OpsSiteState>` CoW reads, transparent legacy `v1$`-to-Argon2id migration, per-user session caps (`16`), app-deletion state purging, bounded brute-force lockouts, `customer_standard`-locked public signup, unfulfilled-refund reservation release, duplicate-SKU coalescing, and append-only `AuditRecord` logging. |
| `UI` (Rust) | [`src/ui/cms_ops_api.rs`](../../src/ui/cms_ops_api.rs), [`src/ui/cms_portal_renderer.rs`](../../src/ui/cms_portal_renderer.rs), [`src/ui/cms_host.rs`](../../src/ui/cms_host.rs), [`src/ui/cms_nav.rs`](../../src/ui/cms_nav.rs) | Non-blocking `spawn_blocking`-dispatched REST endpoints for `/auth/*`, `/ops/*`, and `/portal`, plus footer `Portal & Admin` link and custom-domain `/portal` host routing. |
| `UI` (Frontend) | [`frontend/src/lib/admin-ops-client.ts`](../../frontend/src/lib/admin-ops-client.ts), [`frontend/src/lib/cms-portal-source.ts`](../../frontend/src/lib/cms-portal-source.ts), [`frontend/src/components/workspace/CmsAdminPanel.tsx`](../../frontend/src/components/workspace/CmsAdminPanel.tsx), [`frontend/src/components/workspace/CmsAdminAuthBar.tsx`](../../frontend/src/components/workspace/CmsAdminAuthBar.tsx), [`frontend/src/components/workspace/CmsAdminCommerceView.tsx`](../../frontend/src/components/workspace/CmsAdminCommerceView.tsx), [`frontend/src/components/workspace/CmsAdminSupportView.tsx`](../../frontend/src/components/workspace/CmsAdminSupportView.tsx), [`frontend/src/components/workspace/CmsAdminRbacView.tsx`](../../frontend/src/components/workspace/CmsAdminRbacView.tsx) | Studio `/admin/:appId` console with Owner SSO, live Customer/Staff switcher, RBAC directory + Revoke Sessions, Password Rotation, Customer 360° detail view, Suppliers & Inventory Movement ledger, Orders/Fulfillment/Cancel/Refunds, Support Tickets/Internal Notes/Returns/Tasks, Audit Log, and per-site token-isolated client SPA `#/portal` embedding. |

---

## 2. RBAC Separation: Customer Users vs. Staff Roles

| Identity Boundary | Roles | Granted Scope |
| :--- | :--- | :--- |
| **Customer CMS Users** (`AccountKind::Customer`, `cusr_` token) | `customer_standard`, `customer_vip` | Scoped strictly to own `CmsCustomer` profile, active catalog, placing orders for self, viewing own orders/payments/shipments, opening/replying to own tickets (internal staff notes redacted), and requesting returns. Blocked (`403 Forbidden`) from admin login (`required_portal: "admin"`) and all admin mutations. |
| **Staff Admin Operators** (`AccountKind::Staff`, `cadm_` token) | `site_owner`, `ops_admin`, `commerce_manager`, `support_agent`, `warehouse_operator`, `auditor_readonly` | Enforced via `authorize_staff`: e.g. `support_agent` manages tickets & customer lookup without adjusting warehouse inventory or RBAC roles; `warehouse_operator` adjusts stock & fulfills/ships orders without issuing financial refunds; `auditor_readonly` inspects customers, orders, stock, and `AuditRecord` logs without mutations; only `site_owner` can grant or revoke `site_owner`. |

---

## 3. Portal Auth & Operations Endpoints

- `GET /v1/cms/sites/:slug/portal` — SSR Customer & Staff Portal HTML matching site theme and locale.
- `POST /v1/cms/sites/:slug/auth/register` — Registers `customer_standard` publicly (rejects anonymous `customer_vip` & staff escalation with `403`); accepts `CustomerVip` and `Staff` role creation only from authorized admins or owning tenant Bearer.
- `POST /v1/cms/sites/:slug/auth/login` — Authenticates email + salted password; enforces `required_portal: "admin"` barrier against customer accounts; logs `AuditRecord`.
- `POST /v1/cms/sites/:slug/auth/owner-sso` — Owning GALXAI tenant Bearer SSO mints `SiteOwner` session.
- `POST /v1/cms/sites/:slug/auth/logout`, `GET /v1/cms/sites/:slug/auth/me`, and `POST /v1/cms/sites/:slug/auth/password` (rotates password & revokes sibling sessions)
- `GET /v1/cms/sites/:slug/ops/overview` & `/ops/catalog`
- `GET/POST /v1/cms/sites/:slug/ops/users`, `PUT /ops/users/:user_id/role`, and `POST /ops/users/:user_id/revoke-sessions`
- `POST /v1/cms/sites/:slug/ops/customers` & `GET /ops/customers/:customer_id`
- `POST /v1/cms/sites/:slug/ops/suppliers`, `POST /ops/products`, `POST /ops/inventory/adjust`
- `POST /v1/cms/sites/:slug/ops/orders`, `POST /ops/orders/:order_id/status`, `POST /ops/orders/:order_id/fulfill`, `POST /ops/orders/:order_id/refund`
- `POST /v1/cms/sites/:slug/ops/tickets`, `POST /ops/tickets/:ticket_id/messages`, `PUT /ops/tickets/:ticket_id`
- `POST /v1/cms/sites/:slug/ops/returns`, `POST /ops/returns/:return_id/process`
- `POST /v1/cms/sites/:slug/ops/tasks`, `POST /ops/tasks/:task_id/resolve`
- **Verification**: Exercised by [`tests/cms_ops.rs`](../../tests/cms_ops.rs), [`tests/cms_ops_hardening.rs`](../../tests/cms_ops_hardening.rs), [`tests/cms_ops_distributed.rs`](../../tests/cms_ops_distributed.rs) (shared-disk multi-replica race & stateless Redis Pub/Sub coherence + legacy `v1$`-to-Argon2id upgrade), and frontend tests in [`frontend/tests/app-builder.test.ts`](../../frontend/tests/app-builder.test.ts).
