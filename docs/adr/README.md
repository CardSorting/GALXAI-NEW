<!-- [LAYER: CORE] -->

# Architecture Decision Records (ADRs)

This directory contains the formal **Architecture Decision Records (ADRs)** for the **HEAV3NS Federated Inference Fabric (`galxai`)**. Each ADR documents the context, decision, implementation touchpoints, and trade-offs of a foundational architectural choice.

---

## Decision Log

| ADR | Title | Status | Primary Modules |
| :--- | :--- | :---: | :--- |
| [**ADR-0001**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0001-federated-byok-shard-and-pool-architecture.md) | Federated BYOK Shard & Workload Pool Architecture (Aligned from GALXAI ADR-0126) | **Accepted** | [`src/domain/shard.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs), [`src/domain/pool.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/pool.rs), [`src/federation.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs) |
| [**ADR-0002**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0002-durable-execution-runs-and-transactional-outbox.md) | Durable Execution Runs (`ExecutionRun`) & Transactional Outbox Pattern | **Accepted** | [`src/domain/run.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs), [`src/ledger.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/ledger.rs), [`src/execution.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs) |
| [**ADR-0003**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0003-tenant-bound-aead-credential-encryption.md) | Tenant-Bound `AES-256-GCM` Credential Encryption with Context AAD & Salted Nonces | **Accepted** | [`src/plumbing/crypto.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/crypto.rs), [`src/crypto.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/crypto.rs) |
| [**ADR-0004**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0004-r2-immutable-event-segments-and-manifest-durability.md) | Separating Live Streaming (`StreamHubDO`) from Artifact Durability (`R2ObjectStore`) | **Accepted** | [`src/storage.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/storage.rs), [`src/execution.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs), [`src/api.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/api.rs) |
| [**ADR-0005**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0005-unknown-run-state-and-no-unsafe-retry-on-timeout.md) | `UNKNOWN` Run State & Execution-Authority Policy Against Unsafe Retries | **Accepted** | [`src/execution.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs), [`src/domain/run.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs) |
| [**ADR-0006**](file:///Users/bozoegg/Desktop/GALXAI/docs/adr/ADR-0006-joy-zoning-v10-ddd-and-poison-resilient-state.md) | Joy-Zoning v10 Layer Sovereignty, DDD Specifications, JoyRide Cache & `SharedState<T>` | **Accepted** | [`src/plumbing/joy_zoning.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/joy_zoning.rs), [`src/plumbing/sync.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/sync.rs), [`src/core/joyride/`](file:///Users/bozoegg/Desktop/GALXAI/src/core/joyride/mod.rs) |

