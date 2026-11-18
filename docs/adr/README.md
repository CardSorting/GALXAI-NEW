<!-- [LAYER: UI] -->

# Architecture Decision Records (ADRs)

This directory contains the **Architecture Decision Records (ADRs)** for the GALXAI Rust workspace. ADRs distinguish implementation in the local model from target external integrations; an accepted design record does not imply production deployment.

---

## Decision Log

| ADR | Title | Status | Primary Modules |
| :--- | :--- | :---: | :--- |
| [**ADR-0001**](ADR-0001-federated-byok-shard-and-pool-architecture.md) | Federated BYOK Shard & Workload Pool Architecture (Aligned from GALXAI ADR-0126) | **Accepted** | [`src/domain/shard.rs`](../../src/domain/shard.rs), [`src/domain/pool.rs`](../../src/domain/pool.rs), [`src/federation.rs`](../../src/federation.rs) |
| [**ADR-0002**](ADR-0002-durable-execution-runs-and-transactional-outbox.md) | Durable Execution Runs (`ExecutionRun`) & Transactional Outbox Pattern | **Accepted** | [`src/domain/run/mod.rs`](../../src/domain/run/mod.rs), [`src/ledger.rs`](../../src/ledger.rs), [`src/execution.rs`](../../src/execution.rs) |
| [**ADR-0003**](ADR-0003-tenant-bound-aead-credential-encryption.md) | Tenant-Bound `AES-256-GCM` Credential Encryption with Context AAD & Salted Nonces | **Accepted** | [`src/plumbing/crypto.rs`](../../src/plumbing/crypto.rs), [`src/crypto.rs`](../../src/crypto.rs) |
| [**ADR-0004**](ADR-0004-r2-immutable-event-segments-and-manifest-durability.md) | Separating Live Streaming (`StreamHubDO`) from Artifact Durability (`R2ObjectStore`) | **Accepted** | [`src/storage.rs`](../../src/storage.rs), [`src/execution.rs`](../../src/execution.rs), [`src/api.rs`](../../src/api.rs) |
| [**ADR-0005**](ADR-0005-unknown-run-state-and-no-unsafe-retry-on-timeout.md) | `UNKNOWN` Run State & Execution-Authority Policy Against Unsafe Retries | **Accepted** | [`src/execution.rs`](../../src/execution.rs), [`src/domain/run/mod.rs`](../../src/domain/run/mod.rs) |
| [**ADR-0006**](ADR-0006-joy-zoning-v10-ddd-and-poison-resilient-state.md) | Joy-Zoning v10 Layer Sovereignty, DDD Specifications, JoyRide Cache & `SharedState<T>` | **Accepted** | [`src/plumbing/joy_zoning.rs`](../../src/plumbing/joy_zoning.rs), [`src/plumbing/sync.rs`](../../src/plumbing/sync.rs), [`src/core/joyride/`](../../src/core/joyride/mod.rs) |
| [**ADR-0007**](ADR-0007-selective-execution-with-direct-bypass.md) | Selective Execution with Explicit Direct Bypass | **Accepted for offline study only** | [`src/core/simulation/production_candidate.rs`](../../src/core/simulation/production_candidate.rs), [`src/core/simulation/capacity_study.rs`](../../src/core/simulation/capacity_study.rs), [`src/domain/simulation/mod.rs`](../../src/domain/simulation/mod.rs) |
| [**ADR-0008**](ADR-0008-cms-live-messenger-chat-and-tenant-isolation.md) | CMS Live Messenger Chat Isolation, O(1) SSE Routing & Grounded Draft Synthesis | **Accepted** | [`src/domain/cms/chat.rs`](../../src/domain/cms/chat.rs), [`src/infrastructure/cms_chat.rs`](../../src/infrastructure/cms_chat.rs), [`src/ui/cms_chat_api.rs`](../../src/ui/cms_chat_api.rs) |
| [**ADR-0009**](ADR-0009-three-boundary-tenant-application-isolation.md) | Three-Boundary Tenant, Application & Installation Isolation | **Accepted** | [`src/domain/isolation/`](../../src/domain/isolation/mod.rs), [`src/infrastructure/isolation_store.rs`](../../src/infrastructure/isolation_store.rs), [`src/core/isolation_guard.rs`](../../src/core/isolation_guard.rs), [`src/ui/isolation_api.rs`](../../src/ui/isolation_api.rs) |
| [**ADR-0010**](ADR-0010-hybrid-json-theme-and-template-architecture.md) | Hybrid Canonical JSON Theme Schema, SemVer Pinning & Non-Destructive Site Bindings | **Accepted** | [`src/domain/cms/themes/`](../../src/domain/cms/themes/mod.rs), [`src/infrastructure/cms_theme_store.rs`](../../src/infrastructure/cms_theme_store.rs), [`src/core/cms_themes.rs`](../../src/core/cms_themes.rs), [`src/ui/cms_theme_api.rs`](../../src/ui/cms_theme_api.rs), [`src/ui/cms_theme_css.rs`](../../src/ui/cms_theme_css.rs) |

## Template

- [ADR template](0000-adr-template.md) — status, context, options, decision, consequences, and verification.

