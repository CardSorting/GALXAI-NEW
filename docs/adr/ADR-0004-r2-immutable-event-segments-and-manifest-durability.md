<!-- [LAYER: UI] -->

# ADR-0004: R2 Immutable Event Segments & Result Manifest Durability

- **Status**: Accepted
- **Date**: 2026-11-07
- **Implementation**: [`src/storage.rs`](../../src/storage.rs), [`src/execution.rs`](../../src/execution.rs), [`src/api.rs`](../../src/api.rs)

---

## Status

Accepted. Revisit this decision if its stated constraints or assumptions change.

**Implementation boundary:** `StreamHubDO` is an in-process broadcast hub and `R2ObjectStore` is a process-local map. Segment ordering, conditional writes, checksums, replay, and result retrieval are modeled and tested locally; persistence across process termination and Cloudflare R2 semantics are not established.

## Context

The target system needs both low-latency live delivery and replayable final artifacts. The local model separates broadcast delivery from stored event segments so those contracts can be tested. It does not yet compare a real SQL database with object storage or survive object-store/process eviction.

---

## Decision

We separate **live event delivery** from **artifact durability**:

1. **Live Fan-Out via `StreamHubDO`**:
   - [`StreamHubDO`](../../src/execution.rs#L27-L73) maintains an in-memory `tokio::sync::broadcast` channel and monotonic sequence counter per `(tenant_id, run_id)` while the run is active, and evicts the channel via `close_run` immediately upon run completion.
2. **Immutable Sequenced Event Segments in `R2ObjectStore`**:
   - Every emitted [`RunEvent`](../../src/domain/run.rs#L195-L200) (`run.started`, `response.delta`, `response.tool_call`, `run.completed`) is written to `tenants/{tenant_id}/runs/{run_id}/events/{seq:06}.json` using conditional write [`R2ObjectStore::put_if_absent`](../../src/storage.rs#L45-L53).
   - Reconnecting clients pass `Last-Event-ID: <cursor>` to `GET /v1/runs/:run_id/events`, which invokes [`R2ObjectStore::list_event_segments(tenant_id, run_id, last_event_id)`](../../src/storage.rs#L100-L129) to replay only events with `id > cursor`.
3. **Final Result & SHA-256 `ResultManifest`**:
   - Upon completion, [`R2ObjectStore::store_result_and_manifest`](../../src/storage.rs#L132-L174) persists `result.json` (`NormalizedResult`) and `manifest.json` (`ResultManifest`) containing `input_checksum_sha256`, `result_checksum_sha256`, ordered `event_segment_keys`, `usage`, and `terminal_status`.

---

## Consequences

- **Positive**:
  - The local ledger model stores a manifest key and usage record while the local object-store model holds artifacts and verifies checksums.
  - A client can disconnect and reconnect while the process remains alive; event/result lookups exercise the retrieval contract.
  - Recovery code can inspect objects retained by the local store in a test. This does not establish recovery after process loss.
- **Negative / Trade-offs**:
  - The local implementation keeps all artifact bytes in memory, so large or long-running workloads are not a production persistence test. A real adapter must define durability, consistency, retention, and batching behavior.

## Verification

The decision is covered by `cargo test` (test_08_09_browser_disconnect_and_reconnect_replays_events and test_13_14_result_persistence_usage_attribution_and_http_gateway) and the applicable architecture checks. Run `npm run verify` before changing this decision or its implementation.
