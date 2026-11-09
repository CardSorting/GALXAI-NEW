<!-- [LAYER: CORE] -->

# KB-02: Domain Model, Aggregates & State Machine

## 1. Overview of the Domain Layer (`src/domain/`)

Under **Joy-Zoning v10 + DDD**, the Domain layer ([`src/domain/mod.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/mod.rs)) has **zero dependencies** on Core, Infrastructure, or UI modules, and is forbidden from using async I/O or synchronization lock primitives.

It defines three primary Aggregate Roots:
1. [`Shard`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L76-L88) — A tenant-owned provider connection, its encrypted credential envelope, capability evidence, and concurrency/cooldown state.
2. [`WorkloadPool`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/pool.rs#L28-L37) — A workload-scoped routing group referencing compatible shards within a single tenant boundary.
3. [`ExecutionRun`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L102-L119) — The durable execution lifecycle entity tracking a single inference request from creation to delivery.

---

## 2. Value Objects & Identifier Invariants (`src/domain/identity.rs`)

All domain identifiers ([`TenantId`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/identity.rs#L34), [`ShardId`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/identity.rs#L54), [`PoolId`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/identity.rs#L74), [`RunId`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/identity.rs#L94)) are validated through [`validate_identifier`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/identity.rs#L10-L30):
- Must not be empty after trimming whitespace.
- Maximum length of `128` characters.
- Must not contain `/`, `\`, `..`, or ASCII/Unicode control characters (preventing R2 key path traversal).

---

## 3. Shard Aggregate (`src/domain/shard.rs`)

### Key Types
- [`ProviderKind`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L16-L20): `OpenAI`, `Anthropic`, `Google`.
- [`Capability`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L34-L40): `Reasoning`, `LowLatency`, `ToolsAndCode`, `Streaming`, `Vision`.
- [`ModelEvidence`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L43-L48):
  - `model_id: String`
  - `capabilities: BTreeSet<Capability>`
  - `verified_at: DateTime<Utc>`
  - `expires_at: Option<DateTime<Utc>>`
- [`ShardAvailability`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L61-L65): `Eligible`, `Cooldown`, `Revoked`.

### Invariants
- **Capability Freshness**: [`Shard::supports(model, required_caps, now)`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L90-L100) returns `true` only if `model_evidence` contains `model`, `evidence.is_fresh_at(now)` is `true` (`expires_at` is `None` or `now < expires_at`), and every capability in `required_caps` is present.
- **Availability Resolution**: [`Shard::is_available_at(now)`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L102-L114) returns `false` if `Revoked`, or if `cooldown_until` is in the future (`now < until`). Once `now >= until`, a shard in `Cooldown` automatically becomes eligible for selection and transitions back to `ShardAvailability::Eligible` on lease acquisition.
- **Bounded Failure History**: [`Shard::record_failure`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L121-L127) caps `failure_history` at [`MAX_SHARD_FAILURE_HISTORY`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L12) (`64` entries) by draining oldest entries first.

---

## 4. WorkloadPool Aggregate & Leases (`src/domain/pool.rs`)

A `Shard` can participate in multiple `WorkloadPool`s simultaneously without duplicating its encrypted credential.

- [`SelectionPolicy`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/pool.rs#L21-L25):
  - `LeastLoaded`: Selects the eligible shard with the fewest `active_leases.len()` (tie-breaking deterministically by `shard_id`).
  - `ProviderPreference(Vec<ProviderKind>)`: Ranks eligible shards by preferred provider order first, then by `active_leases.len()`, then by `shard_id`.
  - `RoundRobin`: Cycles across eligible shards using `PoolCoordinatorDO`'s monotonic `rr_cursor`.
- [`Lease`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/pool.rs#L11-L18): Represents an exclusive concurrency slot reservation (`lease_id`, `run_id`, `pool_id`, `shard_id`, `tenant_id`, `acquired_at`).

---

## 5. ExecutionRun & The 14-State Lifecycle Machine (`src/domain/run.rs`)

[`RunStatus`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L14-L29) governs the lifecycle of every [`ExecutionRun`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L102-L119). Illegal transitions are rejected with `FabricError::InvalidStateTransition`.

### State Diagram

```mermaid
stateDiagram-v2
    [*] --> CREATED
    CREATED --> VALIDATING
    VALIDATING --> REJECTED : Invalid input
    VALIDATING --> ROUTING : Input stored in R2
    ROUTING --> REJECTED : UnsupportedCapability (422)
    ROUTING --> UNAVAILABLE : NoAvailableCapacity (503)
    ROUTING --> RESERVED : Lease acquired in PoolCoordinatorDO
    RESERVED --> DISPATCHED : Outbox flushed to DispatchQueue
    RESERVED --> UNKNOWN : Stalled after claim / ambiguous crash
    RESERVED --> FAILED : Fatal pre-dispatch error
    DISPATCHED --> STREAMING : Runner claims execution (attempt_id)
    DISPATCHED --> FINALIZING : Non-streaming fast completion
    DISPATCHED --> FAILED : Decryption / auth failure
    DISPATCHED --> UNKNOWN : Timeout / crash after claim
    STREAMING --> FINALIZING : Provider stream completed
    STREAMING --> FAILED : Provider 429 or upstream error
    STREAMING --> UNKNOWN : Provider timeout or mid-stream crash
    FINALIZING --> SUCCEEDED : R2 manifest + D1 attribution committed
    FINALIZING --> FAILED : Settlement failure
    SUCCEEDED --> DELIVERED : Client fetches GET /v1/runs/{id}/result
    UNKNOWN --> RECONCILING : Operator calls reconcile_unknown_run
    RECONCILING --> SUCCEEDED : Recovered result persisted to R2
    RECONCILING --> FAILED : Confirmed upstream non-execution
    RECONCILING --> UNKNOWN : Reconciliation inconclusive
```

### State Reference Table

| State | Terminal? | Meaning |
| :--- | :---: | :--- |
| `CREATED` | No | Initial record allocated in `D1Ledger` (and indexed by `idempotency_key` if supplied). |
| `VALIDATING` | No | Request validated; prompt payload being persisted to `R2ObjectStore` (`input.json`). |
| `REJECTED` | **Yes** | Request failed validation or requested an unsupported model/capability (`422 Unprocessable Entity`). |
| `ROUTING` | No | `FederationRouter` and `PoolCoordinatorDO` evaluating pool/shard eligibility and capacity. |
| `UNAVAILABLE` | **Yes** | Capability matched, but all eligible shards/pools are at max concurrency or in cooldown (`503 Service Unavailable`). |
| `RESERVED` | No | Shard lease acquired (`lease_id` bound) and `OutboxDispatchEntry` written transactionally in `D1Ledger`. |
| `DISPATCHED` | No | Outbox entry marked dispatched and `QueueMessage { tenant_id, run_id }` placed on `DispatchQueue`. |
| `STREAMING` | No | Runner worker atomically claimed execution (`attempt_id` generated) and is streaming/executing against provider. |
| `FINALIZING` | No | Provider output completed; R2 `result.json` and `manifest.json` written; committing D1 attribution. |
| `SUCCEEDED` | **Yes** | Run settled in `D1Ledger`, usage attributed, shard lease released, `run.completed` emitted. |
| `DELIVERED` | **Yes** | Tenant explicitly retrieved the final `NormalizedResult` via `GET /v1/runs/:run_id/result`. |
| `FAILED` | **Yes** | Terminal execution failure (e.g., 429 rate limit, revoked key, confirmed failed reconciliation); lease released. |
| `UNKNOWN` | No | Ambiguous outcome (provider timeout after transmission or runner crash mid-stream). Blocks automatic re-execution. |
| `RECONCILING` | No | Active reconciliation in progress via [`HeavensFabric::reconcile_unknown_run`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs#L583-L626). |

---

## 6. DDD Specifications & Domain Events (`src/domain/specifications.rs`)

- [`Specification<T>`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/specifications.rs#L12-L14):
  - [`ShardCapabilitySpecification`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/specifications.rs#L18-L33): Evaluates provider filter, model support, required capabilities, and evidence freshness.
  - [`ShardAdmissionSpecification`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/specifications.rs#L38-L52): Evaluates pool-local cooldown, shard-level cooldown/availability, and active lease capacity.
- [`FabricDomainEvent`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/specifications.rs#L57-L100): Structured domain events (`ShardRegistered`, `ShardCredentialRotated`, `ShardRevoked`, `ShardEnteredCooldown`, `RunStatusTransitioned`, `RunCompletedWithAttribution`).
