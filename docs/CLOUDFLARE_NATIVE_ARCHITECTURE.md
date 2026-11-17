<!-- [LAYER: UI] -->
# Cloudflare-Native Deployment Architecture

GALXAI maps every infrastructure plane directly onto Cloudflare-native services with zero non-Cloudflare brokers or external databases:

| GALXAI Plane | Cloudflare-Native Service | Implementation |
|---|---|---|
| Edge HTTP Gateway & Cron | **Cloudflare Workers** + **Cron Triggers** | [cloudflare/src/worker.ts](../cloudflare/src/worker.ts), [cloudflare/src/worker_edge.ts](../cloudflare/src/worker_edge.ts), [cloudflare/src/worker_commerce.ts](../cloudflare/src/worker_commerce.ts), [cloudflare/wrangler.toml](../cloudflare/wrangler.toml) |
| Authoritative Ledger, Edge Order Cache & Outbox | **Cloudflare D1** (Serverless SQLite) | [0001_initial_schema.sql](../cloudflare/migrations/0001_initial_schema.sql), [0002_auth_accounts_rbac.sql](../cloudflare/migrations/0002_auth_accounts_rbac.sql), [0003_tier_shard_quotas.sql](../cloudflare/migrations/0003_tier_shard_quotas.sql), [0004_product_domain_integrity.sql](../cloudflare/migrations/0004_product_domain_integrity.sql), [0005_run_identity_columns.sql](../cloudflare/migrations/0005_run_identity_columns.sql), [0006_account_password_auth.sql](../cloudflare/migrations/0006_account_password_auth.sql), [0007_edge_commerce_and_email.sql](../cloudflare/migrations/0007_edge_commerce_and_email.sql), [0008_d1_state_version_and_email_dedup.sql](../cloudflare/migrations/0008_d1_state_version_and_email_dedup.sql), `CloudflareD1Client` in [cloudflare.rs](../src/infrastructure/cloudflare.rs) |
| Immutable Artifacts, Events & CAS | **Cloudflare R2** (S3 SigV4 + conditional `If-Match`/`If-None-Match`) | `CloudflareR2Client` (`CasPutOutcome`, `put_object_conditional`) in [cloudflare.rs](../src/infrastructure/cloudflare.rs) |
| Live SSE Fanout, Single-Flight & CMS Coherence | **Cloudflare Durable Objects** (SQLite-backed) | `StreamHubDO`, `SingleFlightDO`, `CmsCoordinationDO` in [cloudflare/src/durable_objects.ts](../cloudflare/src/durable_objects.ts), `CloudflareCoordinationClient` in [cf_coordination.rs](../src/infrastructure/cf_coordination.rs), shared `multi_thread` `BRIDGE_RT` sync bridge in [r2_coherence.rs](../src/infrastructure/r2_coherence.rs) |
| Async Run Dispatch & DLQ | **Cloudflare Queues** (`galxai-dispatch-queue` + DLQ) | `CloudflareQueueClient` in [cloudflare.rs](../src/infrastructure/cloudflare.rs) |
| Edge Tenant Auth & Cart Cache | **Cloudflare Workers KV** | `TOKEN_CACHE` in [cloudflare/wrangler.toml](../cloudflare/wrangler.toml), `handleEdgeCommerceRoute` in [worker_commerce.ts](../cloudflare/src/worker_commerce.ts) |
| Transactional & Inbound Order Email | **Cloudflare Email Service Beta** (`[[send_email]]` + Worker `email()` + Email Sending API) | [worker_email.ts](../cloudflare/src/worker_email.ts), [cloudflare_email.ts](../src/infrastructure/cloudflare_email.rs), [cms_ops_email.rs](../src/infrastructure/cms_ops_email.rs), [cms_ops_email_d1.rs](../src/infrastructure/cms_ops_email_d1.rs) |
| Upstream Provider Proxy & Caching | **Cloudflare AI Gateway** | `CloudflareAiGateway` in [cloudflare.rs](../src/infrastructure/cloudflare.rs), `GALXAI_CF_AI_GATEWAY` in [providers.rs](../src/providers.rs) |
| Isolated `AgentEngine` Runtime | **Cloudflare Containers** + `HEAV3NS-MICRO` (`bwrap`) | `GalxaiContainer` in [cloudflare/wrangler.toml](../cloudflare/wrangler.toml), [Dockerfile](../Dockerfile), [docker/Dockerfile](../docker/Dockerfile), [docker/docker-compose.yml](../docker/docker-compose.yml) (`galxai serve --cloudflare`, `UID 10001`, `/var/lib/galxai/data`, `GALXAI_RUNTIME=heav3ns`) |

## Container & Edge Runtime Integration

`galxai serve --cloudflare` (or `GALXAI_CLOUDFLARE=1`) binds exclusively to Cloudflare-native services with zero Redis (combining `--cloudflare` with `--redis-url` / `GALXAI_REDIS_URL` is rejected): `D1Ledger` uses `CloudflareD1Client` ordered FIFO SQL mirroring + cold-start/on-demand D1 hydration (`hydrate_startup_from_cloudflare`, `hydrate_run_context_from_cloudflare`), `DispatchQueue` uses `CloudflareQueueClient` (with lease pull + ack), `R2ObjectStore` uses `CloudflareR2Client` (ordered SigV4 write-through, conditional `If-Match` / `If-None-Match: *` CAS & lease locking, selective CAS bypass for `< 16 KiB` inputs, and ETag/body read-through via `get_bytes_fresh` / `retrieve_result_async` / `load_manifest_async`), `CmsOpsStore` and `Heav3nsPressBridge` synchronize via `CmsCoordinationDO` SQLite (`GALXAI_CF_COORDINATION_URL` + `GALXAI_INTERNAL_SECRET`) with automatic fallback to native Cloudflare R2 S3 conditional ETag CAS + R2 leases when `GALXAI_CF_COORDINATION_URL` is omitted, `StreamHubDO` ordered HTTP publish forwarding (`GALXAI_CF_STREAM_HUB_URL`), `POST /internal/execute` for Worker-to-Container dispatch, and upstream provider calls to `GALXAI_CF_AI_GATEWAY` (including `workers-ai`). `StreamHubDO` persists SSE/WebSocket events in Durable Object SQLite storage for `Last-Event-ID` replay, emits unwrapped SSE `data:` frames matching the Rust server, throttles D1 `heartbeat_at` updates to once per 15s via `waitUntil`, terminates SSE streams cleanly on terminal run events, and supports WebSocket Hibernation; `SingleFlightDO` coordinates `Idempotency-Key` / `x-galxai-single-flight` run submissions at the edge (incorporating request digest, releasing failed runs via `/release`, serving completed follower hits directly from R2, and selectively bypassing `x-galxai-bypass: true` or unkeyed cold runs).

## Auth, Accounts & Separation of Roles and Responsibilities

[0002_auth_accounts_rbac.sql](../cloudflare/migrations/0002_auth_accounts_rbac.sql) establishes multi-account tenancy (`accounts`, `tenants`, `tenant_memberships`), role-scoped API tokens (`api_tokens`), edge sessions (`auth_sessions`), security audit logging (`auth_audit_log`), and six canonical roles enforcing separation of duties (`tenant_owner`, `security_admin`, `platform_operator`, `inference_developer`, `auditor_readonly`, `service_worker`), while [0005_run_identity_columns.sql](../cloudflare/migrations/0005_run_identity_columns.sql) adds `requested_pool_id` / `requested_provider` columns for `ExecutionRun` D1 parity. [cloudflare/src/worker_auth.ts](../cloudflare/src/worker_auth.ts), [cloudflare/src/worker_edge.ts](../cloudflare/src/worker_edge.ts), and [cloudflare/src/worker.ts](../cloudflare/src/worker.ts) join active `tenants`/`accounts`, cache resolved principals in KV (`TOKEN_CACHE`), fast-reject malformed `cusr_`/`cadm_` bearer tokens with constant-time SHA-256 hash equality, enforce per-route permissions at the edge (gating `/v1/cms/sites/:slug/auth/owner-sso`, `/v1/cms/sites/:slug/admin`, `/v1/cms/apps*`, and mutating CMS management routes while exempting public storefront/portal CMS routes), forward `x-galxai-tenant-id` alongside `x-galxai-internal-secret` verified by [`verify_internal_secret`](../src/api.rs), support `ctx.container` fetch parity, verify shard ownership on `PUT /v1/shards/:shard_id/quota`, retry unmirrored `DISPATCH_QUEUE` deliveries, prune `StreamHubDO` SQLite backlogs to 2,000 rows, record denials in `auth_audit_log`, and expose `/v1/auth/me`, `/v1/auth/roles`, `/v1/auth/audit`, and `/v1/auth/tokens/revoke`. Tier/quota endpoints (`/v1/quotas`, `/v1/quotas/tier`, `/v1/shards/:shard_id/quota`) share [`worker_edge.ts`](../cloudflare/src/worker_edge.ts) handling and are type-checked in [CI](../.github/workflows/ci.yml) (`tsc -p cloudflare/tsconfig.json --noEmit`).

## Tiered Inference Usage & Account Shard Quotas

[0003_tier_shard_quotas.sql](../cloudflare/migrations/0003_tier_shard_quotas.sql) defines canonical inference tiers (`inference_tiers`: `free`, `standard`, `pro`, `enterprise`), per-account tier assignments (`account_tier_assignments`), UTC daily tenant usage counters (`tenant_usage_counters`), and per-shard quotas (`shard_quotas`). `D1Ledger` ([ledger.rs](../src/ledger.rs)), `ShardRegistry::register_shard` ([federation.rs](../src/federation.rs)), `HeavensFabric::submit_run` ([execution.rs](../src/execution.rs)), and [cloudflare/src/worker.ts](../cloudflare/src/worker.ts) enforce shard count, concurrency, daily run, and daily token quotas at both the edge (`POST /v1/runs`) and container runtime, returning `429 quota_exceeded` when limits are reached and exposing `GET /v1/quotas`, `PUT /v1/quotas/tier`, and `PUT /v1/shards/:shard_id/quota`.

## Deployment with Wrangler

```bash
cd cloudflare
npx wrangler d1 create galxai-ledger
npx wrangler d1 migrations apply galxai-ledger --remote
npx wrangler r2 bucket create galxai-r2
npx wrangler queues create galxai-dispatch-queue
npx wrangler queues create galxai-dispatch-dlq
npx wrangler secret put GALXAI_MASTER_SECRET
npx wrangler deploy
```

## Local Internal Testing Mode (Non-Production)

To run an isolated local stack for internal testing without modifying or deploying to Cloudflare production:

1. **Direct Local Rust Server + Frontend**:
   ```bash
   npm run dev:local
   # or directly: cargo run -- serve --local
   ```
   `galxai serve --local` (or `GALXAI_LOCAL=1`) persists state under `.galxai-local/data`, enables loopback HTTP endpoints for local mock/LLM servers, and bootstraps `tenant_A` (`tok_tenant_a_secret`).

2. **Full Local Cloudflare Worker Emulation + Local Rust Container**:
   ```bash
   npm run dev:local:worker
   ```
   Uses [cloudflare/wrangler.local.toml](../cloudflare/wrangler.local.toml) and [cloudflare/local-seed.sql](../cloudflare/local-seed.sql) with `wrangler dev --local`, routing `GalxaiContainer` via `LOCAL_CONTAINER_URL` (`http://127.0.0.1:8080`) while keeping [cloudflare/wrangler.toml](../cloudflare/wrangler.toml) untouched for production.

## Scheduled Cron Sweeps & Multi-Replica CMS Coordination

- **Cron Reservation Sweeper**: The Worker `scheduled()` handler ([`cloudflare/src/worker.ts`](../cloudflare/src/worker.ts), triggered by `[triggers] crons = ["*/1 * * * *"]`) dispatches outbox rows to `DISPATCH_QUEUE` before marking `dispatched = 1`, sweeps stale run heartbeats and stale `cms_edge_carts` (`pruneStaleEdgeCarts`), and invokes `POST /internal/cms/ops/expire-reservations` (authenticated via `x-galxai-internal-secret`) on `GalxaiContainer` (`idFromName("galxai-primary")`) so expired CMS stock reservations are released automatically.
- **Zero-Redis CMS Coordination**: In `--cloudflare` mode, `CmsOpsStore` and `Heav3nsPressBridge` use `CmsCoordinationDO` SQLite leases/CAS (`GALXAI_CF_COORDINATION_URL`, with periodic `state_key` pruning) and R2 conditional S3 `If-Match`/`If-None-Match` preconditions bridged via the shared `multi_thread` `BRIDGE_RT` runtime ([`r2_coherence.rs`](../src/infrastructure/r2_coherence.rs)), while `/ops/payments/webhook` enforces fail-closed Stripe/Adyen HMAC signature verification when `GALXAI_CLOUDFLARE=1`. See [KB-09](knowledgebase/09-cms-admin-panel-rbac-auth-and-enterprise-ops.md).
- **Edge D1/KV Commerce Caching & Cloudflare Email Service Beta**: [0007_edge_commerce_and_email.sql](../cloudflare/migrations/0007_edge_commerce_and_email.sql) and [0008_d1_state_version_and_email_dedup.sql](../cloudflare/migrations/0008_d1_state_version_and_email_dedup.sql) manage `cms_order_tracking_cache` (`state_version` guarded), `cms_edge_carts`, and `cms_email_messages` (unique inbound `cf_message_id` dedup index) in Cloudflare D1. [`worker_commerce.ts`](../cloudflare/src/worker_commerce.ts) serves verified `GET .../ops/orders/:order_id/tracking` from D1 (`HIT-D1`, masked `public_view_json` for email lookup, `404 REJECT-D1` for invalid credentials) while blocking `?email=` D1 cache poisoning (`recipient_email = null` & masked-email verification), pre-guards `POST .../ops/orders/:order_id/reorder` at the edge, caches active carts in Workers KV (`TOKEN_CACHE`, `HIT-KV`) + D1 write-through, evicts `portal_sess:` on `/auth/logout` and `/auth/password`, and honors verified `x-galxai-d1-synced: 1` headers emitted via `D1_SYNC_TRACKER` in [`cms_ops_email_d1.rs`](../src/infrastructure/cms_ops_email_d1.rs). [`CloudflareEmailClient`](../src/infrastructure/cloudflare_email.rs) and [`worker_email.ts`](../cloudflare/src/worker_email.ts) enforce CRLF/single-recipient email checks, while `async email(message, env, ctx)` deduplicates inbound `Message-ID`s, skips automated loops, sends status auto-replies, and forwards `auto_replied_at_edge: true` to Origin.
- **Edge Trust & Stream Hardening**: [`cloudflare/src/worker.ts`](../cloudflare/src/worker.ts) strips incoming `x-galxai-*` trust headers (`x-galxai-permissions`, etc.), preserves `101` WebSocket upgrades untouched by `applyCorsHeaders`, caps `/v1/runs` request bodies at `1 MiB`, forwards `x-galxai-permissions` alongside `GALXAI_INTERNAL_SECRET`, routes all container traffic consistently to `idFromName("galxai-primary")` (with `bootPromise` coalescing in [`durable_objects.ts`](../cloudflare/src/durable_objects.ts)), and forwards Origin-hashed (`$argon2`/`v1$`) logins in [`worker_auth_routes.ts`](../cloudflare/src/worker_auth_routes.ts) while blocking `"enterprise"` self-signup (`403`).

3. **Automated Local E2E Smoke & Worker Edge Tests**:
   ```bash
   npm run verify:worker   # tsc + cloudflare/tests/worker-commerce-email.test.mjs (mocked D1/KV/EMAIL/DO)
   npm run test:local
   # full local Cloudflare Worker (wrangler dev --local) + local Rust server E2E:
   npm run test:local:worker
   # or against an already-running local worker/server:
   node bin/local-test.mjs --url http://127.0.0.1:8787
   ```

## Cloudflare Email Service Beta Environment Configuration

- **Worker Bindings ([`cloudflare/wrangler.toml`](../cloudflare/wrangler.toml), [`cloudflare/wrangler.local.toml`](../cloudflare/wrangler.local.toml))**: Declares `[[send_email]]` (`name = "EMAIL"`), `GALXAI_EMAIL_FROM`, and `GALXAI_EMAIL_FROM_NAME`, plus `async email(message, env, ctx)` for inbound MIME routing.
- **Rust Container (`galxai serve --cloudflare`)**: Supports `GALXAI_CF_EMAIL_WORKER_URL` (dispatches via Worker `/internal/email/send` with `GALXAI_INTERNAL_SECRET`) or Cloudflare REST Email Sending (`CLOUDFLARE_ACCOUNT_ID` + `CLOUDFLARE_API_TOKEN`, optional `CLOUDFLARE_EMAIL_BASE_URL`), alongside `GALXAI_EMAIL_FROM`, `GALXAI_EMAIL_FROM_NAME`, and `GALXAI_PUBLIC_BASE_URL` for magic tracking links.


