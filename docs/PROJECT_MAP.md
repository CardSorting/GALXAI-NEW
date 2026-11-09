<!-- [LAYER: UI] -->
# PROJECT_MAP.md — Architectural Map of the GALXAI Fabric

Complete directory and zone breakdown of the **GALXAI (HEAV3NS Federated Inference Fabric)** codebase under **Joy-Zoning v10 + DDD**.

---

## 1. Zone Inventory & File Breakdown

| Zone | Path | File | Purpose | Formal Contract / Traits |
| :--- | :--- | :--- | :--- | :--- |
| **`DOMAIN`** | `src/domain/interfaces/` | `mod.rs` | Contractual Sovereignty traits for infrastructure adapters and aggregates | `ID1Ledger`, `IR2ObjectStore`, `ICredentialVault`, `IProviderAdapterRegistry`, `IProviderRequest`, `IShard` |
| **`DOMAIN`** | `src/domain/types/` | `mod.rs` | Re-exported pure domain types and DTO models | Aggregates, DTOs, Enums |
| **`DOMAIN`** | `src/domain/` | `identity.rs` | Value objects with path traversal & syntax validation | `TenantId`, `ShardId`, `PoolId`, `RunId` |
| **`DOMAIN`** | `src/domain/` | `errors.rs` | Comprehensive domain error taxonomy | `FabricError` |
| **`DOMAIN`** | `src/domain/` | `shard.rs` | Tenant-owned BYOK shard aggregate & evidence | `Shard`, `ModelEvidence`, `Capability`, `ProviderKind` |
| **`DOMAIN`** | `src/domain/` | `pool.rs` | Workload pool aggregate, selection policy, leases | `WorkloadPool`, `Lease`, `SelectionPolicy` |
| **`DOMAIN`** | `src/domain/` | `run.rs` | ExecutionRun aggregate root & 14-state machine | `ExecutionRun`, `RunStatus`, `NormalizedResult`, `ResultManifest` |
| **`DOMAIN`** | `src/domain/` | `specifications.rs` | DDD Specification pattern & domain events | `Specification<T>`, `ShardCapabilitySpecification`, `ShardAdmissionSpecification` |
| **`DOMAIN`** | `src/domain/` | `mod.rs` | Domain barrel re-exporting pure types & interfaces | - |
| **`CORE`** | `src/` | `execution.rs` | Execution engine, StreamHubDO live SSE, dispatch queue | `HeavensFabric`, `StreamHubDO`, `DispatchQueue` |
| **`CORE`** | `src/` | `federation.rs` | Shard registry, PoolCoordinatorDO leases, router | `ShardRegistry`, `PoolCoordinatorDO`, `FederationRouter` |
| **`CORE`** | `src/` | `lib.rs` | Library composition root & `build_default_fabric` | `build_default_fabric` |
| **`CORE`** | `src/core/joyride/` | `keys.rs` | Deterministic SHA-256 hot-run cache keys | `create_run_hot_cache_key` |
| **`CORE`** | `src/core/joyride/` | `summaries.rs` | Output truncator & token budget enforcer | `summarize_joyride_command_output` |
| **`CORE`** | `src/core/joyride/` | `types.rs` | Hot cache entries, key materials, budget config | `JoyRideBudgetConfig`, `JoyRideCacheEntry` |
| **`CORE`** | `src/core/joyride/` | `mod.rs` | JoyRide hot cache engine & bounded memory store | `JoyRideCache` |
| **`CORE`** | `src/core/` | `mod.rs` | Core layer barrel | - |
| **`INFRASTRUCTURE`** | `src/` | `crypto.rs` | Tenant-bound AES-256-GCM credential vault | Implements `ICredentialVault` |
| **`INFRASTRUCTURE`** | `src/` | `ledger.rs` | Cloudflare D1 ledger & transactional outbox | Implements `ID1Ledger` |
| **`INFRASTRUCTURE`** | `src/` | `storage.rs` | Cloudflare R2 object store, sequenced event segments | Implements `IR2ObjectStore` |
| **`INFRASTRUCTURE`** | `src/` | `providers.rs` | OpenAI, Anthropic, Google adapters & fault injector | Implements `IProviderAdapterRegistry`, `IProviderRequest` |
| **`PLUMBING`** | `src/plumbing/` | `crypto.rs` | Stateless AesGcmVault, constant-time compare, SHA-256 | `AesGcmVault`, `constant_time_eq`, `sha256_hex` |
| **`PLUMBING`** | `src/plumbing/` | `sync.rs` | Poison-resilient `SharedState<T>` RwLock wrapper | `SharedState<T>` |
| **`PLUMBING`** | `src/plumbing/` | `joy_zoning.rs` | Joy-Zoning architectural linter & layer classifier | `validate_joy_zoning`, `ArchitecturalLayer` |
| **`PLUMBING`** | `src/plumbing/` | `mod.rs` | Plumbing layer barrel | - |
| **`UI`** | `src/` | `api.rs` | Axum HTTP Gateway & SSE streaming delivery endpoints | `build_router` |
| **`UI`** | `src/` | `main.rs` | CLI demonstration binary & end-to-end driver | `main()` |
| **`UI`** | `tests/` | `acceptance.rs` | 18 end-to-end acceptance & fault-injection scenarios | 18 test scenarios |
| **`UI`** | Root | `runner.md` | Architectural specification & design narrative | Design document |

---

## 2. Directional Dependency Flow

```
   [ UI ] (api.rs, main.rs, tests)
     │
     ▼
  [ CORE ] (execution.rs, federation.rs, lib.rs, joyride)
     │                     │
     ▼                     ▼
 [ DOMAIN ] ◄───── [ INFRASTRUCTURE ] (crypto.rs, ledger.rs, storage.rs, providers.rs)
(interfaces & types)       │
     │                     │
     ▼                     ▼
       [ PLUMBING ] (crypto.rs, sync.rs, joy_zoning.rs)
```

