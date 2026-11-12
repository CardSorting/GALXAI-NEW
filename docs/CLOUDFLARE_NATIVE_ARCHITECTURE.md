<!-- [LAYER: UI] -->
# Cloudflare-Native Deployment Architecture

GALXAI maps every infrastructure plane directly onto Cloudflare-native services with zero non-Cloudflare brokers or external databases:

| GALXAI Plane | Cloudflare-Native Service | Implementation |
|---|---|---|
| Edge HTTP Gateway & Cron | **Cloudflare Workers** + **Cron Triggers** | [cloudflare/src/worker.ts](../cloudflare/src/worker.ts), [cloudflare/wrangler.toml](../cloudflare/wrangler.toml) |
| Authoritative Ledger & Outbox | **Cloudflare D1** (Serverless SQLite) | [0001_initial_schema.sql](../cloudflare/migrations/0001_initial_schema.sql), `CloudflareD1Client` in [cloudflare.rs](../src/infrastructure/cloudflare.rs) |
| Immutable Artifacts, Events & CAS | **Cloudflare R2** (S3-compatible SigV4) | `CloudflareR2Client` in [cloudflare.rs](../src/infrastructure/cloudflare.rs) |
| Live SSE Fanout & Single-Flight | **Cloudflare Durable Objects** (SQLite-backed) | `StreamHubDO`, `SingleFlightDO` in [cloudflare/src/worker.ts](../cloudflare/src/worker.ts) |
| Async Run Dispatch & DLQ | **Cloudflare Queues** (`galxai-dispatch-queue` + DLQ) | `CloudflareQueueClient` in [cloudflare.rs](../src/infrastructure/cloudflare.rs) |
| Edge Tenant Auth Cache | **Cloudflare Workers KV** | `TOKEN_CACHE` in [cloudflare/wrangler.toml](../cloudflare/wrangler.toml) |
| Upstream Provider Proxy & Caching | **Cloudflare AI Gateway** | `CloudflareAiGateway` in [cloudflare.rs](../src/infrastructure/cloudflare.rs), `GALXAI_CF_AI_GATEWAY` in [providers.rs](../src/providers.rs) |
| Isolated `AgentEngine` Runtime | **Cloudflare Containers** + `HEAV3NS-MICRO` (`bwrap`) | `GalxaiContainer` in [cloudflare/wrangler.toml](../cloudflare/wrangler.toml) (`galxai serve --cloudflare`) |

## Container & Edge Runtime Integration

`galxai serve --cloudflare` (or `GALXAI_CLOUDFLARE=1`) binds `D1Ledger` to `CloudflareD1Client` ordered FIFO SQL mirroring + cold-start/on-demand D1 hydration (`hydrate_startup_from_cloudflare`, `hydrate_run_context_from_cloudflare`), `DispatchQueue` to `CloudflareQueueClient` (with lease pull + ack), `R2ObjectStore` to `CloudflareR2Client` (ordered SigV4 write-through and async read-through via `retrieve_result_async` / `load_manifest_async`), `StreamHubDO` ordered HTTP publish forwarding (`GALXAI_CF_STREAM_HUB_URL`), `POST /internal/execute` for Worker-to-Container dispatch, and upstream provider calls to `GALXAI_CF_AI_GATEWAY` (including `workers-ai`). `StreamHubDO` persists SSE/WebSocket events in Durable Object SQLite storage for `Last-Event-ID` replay, terminates SSE streams cleanly on terminal run events, and supports WebSocket Hibernation; `SingleFlightDO` coordinates `Idempotency-Key` / `x-galxai-single-flight` run submissions at the edge.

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

