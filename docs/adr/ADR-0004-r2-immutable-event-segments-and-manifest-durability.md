<!-- [LAYER: INFRASTRUCTURE] -->

# ADR-0004: R2 Immutable Event Segments & Result Manifest Durability

- **Status**: Accepted
- **Date**: 2026-11-07
- **Implementation**: [`src/storage.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/storage.rs), [`src/execution.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs), [`src/api.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/api.rs)

---

## 1. Context

Clients consuming LLM responses need both **low-latency live token streaming** (Mode A) and **disconnect-resilient event replay and final artifact retrieval** (Mode B). Storing every streaming token delta inside a relational SQL table (D1) creates high write amplification and row bloat, whereas holding events only in Durable Object memory (`StreamHubDO`) risks losing history when the Durable Object evicts or hibernates after completion.

---

## 2. Decision

We separate **live event delivery** from **artifact durability**:

1. **Live Fan-Out via `StreamHubDO`**:
   - [`StreamHubDO`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs#L27-L73) maintains an in-memory `tokio::sync::broadcast` channel and monotonic sequence counter per `(tenant_id, run_id)` while the run is active, and evicts the channel via `close_run` immediately upon run completion.
2. **Immutable Sequenced Event Segments in `R2ObjectStore`**:
   - Every emitted [`RunEvent`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L195-L200) (`run.started`, `response.delta`, `response.tool_call`, `run.completed`) is written to `tenants/{tenant_id}/runs/{run_id}/events/{seq:06}.json` using conditional write [`R2ObjectStore::put_if_absent`](file:///Users/bozoegg/Desktop/GALXAI/src/storage.rs#L45-L53).
   - Reconnecting clients pass `Last-Event-ID: <cursor>` to `GET /v1/runs/:run_id/events`, which invokes [`R2ObjectStore::list_event_segments(tenant_id, run_id, last_event_id)`](file:///Users/bozoegg/Desktop/GALXAI/src/storage.rs#L100-L129) to replay only events with `id > cursor`.
3. **Final Result & SHA-256 `ResultManifest`**:
   - Upon completion, [`R2ObjectStore::store_result_and_manifest`](file:///Users/bozoegg/Desktop/GALXAI/src/storage.rs#L132-L174) persists `result.json` (`NormalizedResult`) and `manifest.json` (`ResultManifest`) containing `input_checksum_sha256`, `result_checksum_sha256`, ordered `event_segment_keys`, `usage`, and `terminal_status`.

---

## 3. Consequences

- **Positive**:
  - `D1Ledger` remains lean and queryable (storing only `result_manifest_key` and `UsageRecord`), while `R2ObjectStore` absorbs arbitrarily large prompts, event streams, and completions.
  - Clients can disconnect at any point during execution, reconnect with `Last-Event-ID`, or skip streaming altogether and fetch `GET /v1/runs/:run_id/result`.
  - Crash recovery (`recover_stalled_runs`) can inspect whether `result.json` already exists in R2 to settle a crashed run as `SUCCEEDED` without re-running inference.
- **Negative / Trade-offs**:
  - Each streaming chunk performs an R2 object put (`events/{seq:06}.json`); in high-frequency token streams, adapters can batch token deltas into coarsened chunks before persistence.

