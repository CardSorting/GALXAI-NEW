<!-- [LAYER: UI] -->
# Changelog

Behavior, interface, and documentation changes are recorded here. Entries describe repository changes and do not imply production deployment or realized customer impact.

## Unreleased

### Added

- Decoupled `HEAV3NS-MICRO` integration from upstream patches by defining `TextDeltaCallback` in `src/domain/interfaces/mod.rs`, implementing GALXAI's incremental multi-dialect SSE adapter in `src/infrastructure/sse_stream.rs` and `src/infrastructure/sse_dialects.rs` (with redirect-disabled `reqwest` client, tool-call accumulation, and secret redaction), and routing non-streaming / Codex OAuth requests through `heav3ns_micro::provider::ILlmProvider::complete` in `src/providers.rs`.
- Added D1 tiered inference usage and account shard quotas (`cloudflare/migrations/0003_tier_shard_quotas.sql`, `src/domain/quota.rs`, `D1Ledger` quota enforcement + WAL/D1 SQL mirroring, `ShardRegistry::register_shard` and `HeavensFabric::submit_run` checks, `GET /v1/quotas`, `PUT /v1/quotas/tier`, `PUT /v1/shards/:shard_id/quota`, and edge pre-admission checks in `cloudflare/src/worker.ts`).
- Applied Commission 15 selective capacity optimizations to Cloudflare-native services: throttled `heartbeat_at` D1 updates in `StreamHubDO` (`waitUntil` once per 15s instead of per-token), selective `SingleFlightDO` bypass + edge R2 result serving for coalesced followers, negative KV token caching (`TOKEN_CACHE`), immutable `ETag`/`Cache-Control` headers on R2 artifacts, and selective `< 16 KiB` CAS write bypass in `R2ObjectStore::with_cloudflare`.
- Added Cloudflare D1 auth, accounts, and RBAC migration (`cloudflare/migrations/0002_auth_accounts_rbac.sql`) with `accounts`, `tenants`, `roles`, `permissions`, `role_permissions`, `tenant_memberships`, `api_tokens`, `auth_sessions`, and `auth_audit_log`, plus edge RBAC enforcement, KV principal caching, and `/v1/auth/*` endpoints in `cloudflare/src/worker.ts`.
- Hardened end-to-end Cloudflare + `HEAV3NS-MICRO` runtime wiring: ordered FIFO D1/R2/StreamHubDO async write pipelines, cold-start and on-demand Cloudflare D1 hydration (`hydrate_startup_from_cloudflare`, `hydrate_run_context_from_cloudflare`), `workers-ai` AI Gateway routing + `tokio::time::timeout` and RAII `TempWorkspaceGuard` cleanup in `src/providers.rs`, and Worker edge hardening (fail-closed `/internal/stream/.../publish`, atomic D1 outbox status transition before `DISPATCH_QUEUE.send`, `heartbeat_at` stale-run reaping, `SingleFlightDO` edge coordination, `GET /v1/shards|pools|usage` edge reads, clean SSE terminal close, and `503` on unavailable `GalxaiContainer`).
- Wired `CloudflareD1Client` SQL mirroring into `D1Ledger` (`CLOUDFLARE_D1_DATABASE_ID`), `StreamHubDO` HTTP publish forwarding (`GALXAI_CF_STREAM_HUB_URL`), async R2 result/manifest read-through (`retrieve_result_async` / `load_manifest_async`), and `POST /internal/execute` (with `GALXAI_INTERNAL_SECRET` verification) for Cloudflare Container dispatch.
- Wired `CloudflareQueueClient` (lease pull + ack) into `DispatchQueue` and `CloudflareR2Client` (write-through + `get_bytes_async` read-through) into `R2ObjectStore`, exposed via `build_production_fabric_with_cloudflare` and `galxai serve --cloudflare`.
- Upgraded `cloudflare/src/worker.ts` with `TOKEN_CACHE` KV + D1 Bearer auth, native D1/R2 edge read handlers, and `StreamHubDO` SQLite event backlog replay + WebSocket Hibernation.
- Added Cloudflare-native infrastructure clients (`CloudflareD1Client`, `CloudflareR2Client` with pure-Rust SigV4, `CloudflareQueueClient`, `CloudflareAiGateway` in `src/infrastructure/cloudflare.rs`), `GALXAI_CF_AI_GATEWAY` routing in `src/providers.rs`, and edge deployment artifacts (`cloudflare/wrangler.toml`, `cloudflare/migrations/0001_initial_schema.sql`, `cloudflare/src/worker.ts`, `docs/CLOUDFLARE_NATIVE_ARCHITECTURE.md`).
- Added `D1Ledger` append-only WAL (`d1_wal.jsonl`) with periodic compaction (`d1_ledger.json`) and cross-process `sync_from_disk`, plus `R2ObjectStore` disk read-through for shared-volume multi-replica deployments.
- Added pure-Rust RESP2 `RedisBus` (`src/infrastructure/distributed.rs`) wiring `DispatchQueue` and `StreamHubDO` pub/sub across split `--role all|gateway|worker` processes (`--redis-url` / `GALXAI_REDIS_URL`).
- Added Tier 2 `AgentEngine` runtime mode (`runtime = "agent"` in `provider_config`) in `src/providers.rs` and Linux `bubblewrap` (`bwrap`) + fail-closed `require_sandbox` enforcement in `HEAV3NS-MICRO` (`docker/Dockerfile` installs `bubblewrap`).
- Added `galxai smoke` CLI subcommand for live external provider smoke testing when provider API keys are configured.
- Added `HEAV3NS-MICRO` (`heav3ns_micro::provider::HttpProvider`) as an in-process production inference runtime behind `ProviderAdapterRegistry::with_heav3ns_runtime` with incremental SSE delta streaming (`HttpProvider::complete_streaming` / `TextDeltaCallback`), SSRF/cleartext endpoint validation (`validate_provider_endpoint`), and secret-redacted error mapping.
- Added async execution runner (`src/core/async_runner.rs`) with `tokio::sync::Notify`-backed `DispatchQueue` wakeups, live SSE streaming on `GET /v1/runs/:run_id/events`, `/healthz` and `/readyz` probes, and `galxai serve` HTTP server with graceful shutdown.
- Added atomic file-backed persistence (`D1Ledger::open`, `R2ObjectStore::open`) with startup crash recovery (`recover_on_startup`) and Docker deployment artifacts (`docker/Dockerfile`, `docker/compose.yaml`).
- Added contributor, security, support, roadmap, and documentation-maintenance guidance with ADR and post-mortem templates.
- Added a GALXAI-specific documentation checker and CI verification gate for required files, Markdown and config/script layer tags, relative links, indexes, and record structure.
- Added structured issue and pull request templates.

### Changed

- Overhauled repository README with open-source presentation standards: hero banners, architecture flowcharts, empirical findings matrices, interactive terminal walkthroughs, REST API reference, and curated documentation links.
- Replaced machine-specific documentation links with repository-relative links and aligned Markdown and config/script layer tags with configured ownership.
- Updated the project map and validation instructions for the current simulation and research modules.
- Clarified that research and economic outputs are modeled unless independently verified in production.

### Research artifacts

- Commission 7–15 reports and presentation artifacts are retained with their input assumptions, source traces, and stated limitations.

## 0.1.0

- Initial federated inference fabric with tenant-owned BYOK shards, workload pools, durable execution runs, and live plus durable result delivery.
- Added strict Joyzoning architecture validation and acceptance coverage for routing, isolation, failure recovery, and streaming.
