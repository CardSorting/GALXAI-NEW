<!-- [LAYER: CORE] -->

# KB-01: System Architecture & Three-Plane Design

## 1. Architectural Vision

The **HEAV3NS Federated Inference Fabric** (`galxai`) transforms the original `GALXAI` shard, pool, and federation abstractions into a cloud-native, multi-tenant inference execution router on Cloudflare Edge primitives.

Instead of acting as a stateless HTTP reverse proxy where a dropped TCP connection loses the user's paid inference response, `galxai` separates responsibilities into **three distinct planes**:

1. **Control Plane**: Tenant authentication, encrypted BYOK shard registration (`ShardRegistry`), capability evidence indexing, workload pool definitions (`WorkloadPool`), and federation routing (`FederationRouter`).
2. **Execution Plane**: Concurrent admission control and lease reservation (`PoolCoordinatorDO`), transactional outbox dispatch (`DispatchQueue`), runner execution claims (`HeavensFabric::execute_queued_run`), and protocol normalization (`ProviderAdapterRegistry`).
3. **Durability & Delivery Plane**: Queryable execution ledger and usage attribution (`D1Ledger`), live event fan-out (`StreamHubDO`), and immutable event segments, final results, and SHA-256 manifests (`R2ObjectStore`).

---

## 2. North-Star Topology Diagram

```mermaid
flowchart TB
    subgraph ClientLayer["HEAV3NS Users & SDKs"]
        Client["User Application / Browser / CLI"]
    end

    subgraph ControlPlane["1. CONTROL PLANE (Identity, Shards, Pools & Federation)"]
        APIGateway["Axum / Workers API Gateway (src/api.rs)"]
        ShardReg["ShardRegistry & CredentialVault (src/federation.rs, src/crypto.rs)"]
        FedRouter["FederationRouter (src/federation.rs)"]
        PoolDO["PoolCoordinatorDO (Tenant + Pool Durable Object)"]
    end

    subgraph ExecutionPlane["2. EXECUTION PLANE (Admission, Dispatch & Provider Normalization)"]
        Queue["DispatchQueue (Cloudflare Queues)"]
        Runner["HeavensFabric Runner Worker (src/execution.rs)"]
        Adapters["ProviderAdapterRegistry (src/providers.rs)"]
    end

    subgraph DurabilityPlane["3. DURABILITY & DELIVERY PLANE (State, Stream & Artifacts)"]
        D1["D1Ledger: Runs, Outbox, Idempotency & Attribution (src/ledger.rs)"]
        StreamHub["StreamHubDO: Live SSE Broadcast (src/execution.rs)"]
        R2["R2ObjectStore: Inputs, Event Segments, Results & Manifests (src/storage.rs)"]
    end

    subgraph ExternalProviders["External Intelligence Providers (BYOK)"]
        OpenAI["OpenAI API"]
        Anthropic["Anthropic API"]
        Google["Google Gemini API"]
    end

    Client -->|"POST /v1/runs, GET /events, GET /result"| APIGateway
    APIGateway --> ShardReg
    APIGateway --> FedRouter
    FedRouter --> PoolDO
    PoolDO <--> D1
    APIGateway -->|"Commit Reservation + Outbox"| D1
    D1 -->|"Flush Outbox"| Queue
    Queue -->|"Dequeue (tenant_id, run_id)"| Runner
    Runner -->|"Claim Execution & Settle"| D1
    Runner -->|"Decrypt Authorized Key"| ShardReg
    Runner -->|"Store/Load Artifacts"| R2
    Runner -->|"Publish Live Events"| StreamHub
    Runner -->|"Execute Normalized Request"| Adapters
    Adapters --> OpenAI
    Adapters --> Anthropic
    Adapters --> Google
    APIGateway -->|"Replay SSE & Fetch Result"| R2
```

---

## 3. Cloudflare Component Allocation

| Cloudflare Substrate | `galxai` Implementation Type | Responsibility |
| :--- | :--- | :--- |
| **Workers** | [`api::build_router`](file:///Users/bozoegg/Desktop/GALXAI/src/api.rs#L16-L33), [`HeavensFabric`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs#L105-L113), [`ProviderAdapterRegistry`](file:///Users/bozoegg/Desktop/GALXAI/src/providers.rs#L43-L45) | Public HTTP gateway, Bearer token authentication, execution runner orchestration, and provider protocol normalization. |
| **Durable Objects (Pool)** | [`PoolCoordinatorDO`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L119-L124) | Keyed by `(tenant_id, pool_id)`. Owns transactional admission, capability-aware shard selection, active concurrency leases, and pool/shard cooldown timers. |
| **Durable Objects (Stream)** | [`StreamHubDO`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs#L27-L30) | Keyed by `(tenant_id, run_id)`. Manages monotonic event sequence numbers and live `tokio::sync::broadcast` channels for connected subscribers. |
| **D1 Database** | [`D1Ledger`](file:///Users/bozoegg/Desktop/GALXAI/src/ledger.rs#L24-L26) | System of record for tenant tokens, encrypted shards, workload pools, `ExecutionRun` state, `(tenant_id, idempotency_key)` index, `OutboxDispatchEntry`, and `AttributionRecord`. |
| **Cloudflare Queues** | [`DispatchQueue`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs#L77-L79) | Asynchronous at-least-once dispatch carrying only [`QueueMessage { tenant_id, run_id }`](file:///Users/bozoegg/Desktop/GALXAI/src/execution.rs#L16-L19)—never plaintext credentials or large prompt payloads. |
| **Cloudflare R2** | [`R2ObjectStore`](file:///Users/bozoegg/Desktop/GALXAI/src/storage.rs#L14-L16) | Strongly consistent object storage holding `input.json`, immutable sequenced event segments (`events/000001.json` via conditional write `put_if_absent`), `result.json`, and `manifest.json`. |
| **Workers Secrets** | [`CredentialVault`](file:///Users/bozoegg/Desktop/GALXAI/src/crypto.rs#L11-L13) / [`AesGcmVault`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/crypto.rs#L35-L37) | Holds only the platform encryption root secret (`master_secret`) used to derive tenant-specific `AES-256-GCM` keys. |

---

## 4. End-to-End Request Lifecycle Sequence

```mermaid
sequenceDiagram
    autonumber
    actor User
    participant GW as Axum API Gateway
    participant D1 as D1Ledger
    participant Fed as FederationRouter
    participant DO as PoolCoordinatorDO
    participant R2 as R2ObjectStore
    participant Q as DispatchQueue
    participant Run as Runner Worker
    participant Hub as StreamHubDO
    participant Prov as ProviderAdapter

    User->>GW: POST /v1/runs (Bearer token + Idempotency-Key)
    GW->>D1: authenticate_token(token)
    GW->>D1: create_or_get_idempotent_run(tenant_id, idempotency_key)
    alt Duplicate Idempotency-Key
        D1-->>GW: Existing ExecutionRun (is_new = false)
        GW-->>User: 202 Accepted (original run_id & URLs)
    else New ExecutionRun
        GW->>D1: transition_run_status(CREATED -> VALIDATING)
        GW->>R2: store_input(tenants/{tenant}/runs/{run}/input.json)
        GW->>D1: transition_run_status(VALIDATING -> ROUTING)
        GW->>Fed: route_and_reserve(tenant_id, run_id, model, caps)
        Fed->>DO: acquire_lease(tenant_id, run_id, model, provider, caps)
        DO->>D1: get_pool_for_tenant & get_shard_for_tenant
        DO->>D1: upsert_shard(active_leases + lease_id)
        DO-->>Fed: (Lease, Shard)
        Fed-->>GW: (WorkloadPool, Lease, Shard)
        GW->>D1: commit_reservation_and_outbox(RESERVED + OutboxDispatchEntry)
        GW->>D1: mark_outbox_dispatched(RESERVED -> DISPATCHED)
        GW->>Q: enqueue(QueueMessage { tenant_id, run_id })
        GW-->>User: 202 Accepted (run_id, status_url, events_url, result_url)
    end

    Note over Q,Run: Asynchronous Runner Execution
    Q->>Run: dequeue() -> QueueMessage { tenant_id, run_id }
    Run->>D1: claim_execution(DISPATCHED -> STREAMING, attempt_id)
    Run->>R2: load_input(tenant_id, run_id)
    Run->>D1: decrypt_authorized_credential(tenant_id, shard_id)
    Run->>R2: store_event_segment(000001.json: run.started)
    Run->>Hub: publish(run.started)
    Run->>Prov: execute(ProviderRequest)
    loop Streaming Chunks (DeltaText / ToolCall)
        Prov-->>Run: ProviderStreamChunk
        Run->>R2: store_event_segment(00000N.json: response.delta)
        Run->>Hub: publish(response.delta)
    end
    Run->>R2: store_event_segment(run.completed)
    Run->>R2: store_result_and_manifest(result.json, manifest.json)
    Run->>D1: commit_terminal_success(FINALIZING -> SUCCEEDED + AttributionRecord)
    Run->>DO: release_lease(tenant_id, lease_id)
    Run->>Hub: publish(run.completed) & close_run()

    User->>GW: GET /v1/runs/{run_id}/result
    GW->>R2: load_result(tenant_id, run_id)
    GW->>D1: transition_run_status(SUCCEEDED -> DELIVERED)
    GW-->>User: 200 OK (NormalizedResult JSON)
```

