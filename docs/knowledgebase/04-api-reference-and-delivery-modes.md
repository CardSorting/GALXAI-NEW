<!-- [LAYER: UI] -->

# KB-04: HTTP API Reference & Delivery Modes

## 1. Authentication & Common Headers

All endpoints in [`src/api.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/api.rs) require a tenant Bearer token:

```http
Authorization: Bearer <tenant-token>
Content-Type: application/json
```

Missing or invalid tokens return `401 Unauthorized`. Attempting to access or collide with another tenant's shard, pool, run, event stream, or result returns `403 Forbidden`.

---

## 2. Two Result Delivery Modes

`galxai` supports two complementary delivery modes built on a **single unified durable execution contract**:

### Mode A — Live Streaming (`StreamHubDO`)
- **Use case**: Interactive chat UIs, real-time code generation, low-latency streaming consumers.
- **Mechanism**: Subscribers attach to `StreamHubDO::subscribe(tenant_id, run_id)` (or poll/stream `GET /v1/runs/:run_id/events`) and receive `run.started`, incremental `response.delta` / `response.tool_call` events, and `run.completed` as they are emitted.

### Mode B — Durable Asynchronous Execution (`R2ObjectStore` + `D1Ledger`)
- **Use case**: Mobile clients on flaky networks, background batch jobs, multi-step reasoning models (`gpt-4o`, `claude-3-7-sonnet`, `gemini-2.5-pro`), browser refreshes.
- **Mechanism**:
  1. `POST /v1/runs` immediately returns `202 Accepted` with `run_id`, `status_url`, `events_url`, and `result_url`.
  2. The client can disconnect at any time; the runner worker continues executing and writing sequenced event segments (`000001.json`, `000002.json`, ...) to R2.
  3. On reconnect, the client sends `GET /v1/runs/:run_id/events` with `Last-Event-ID: <cursor>` to replay only missed events.
  4. When complete, `GET /v1/runs/:run_id/result` retrieves the normalized response from R2 and transitions the run from `SUCCEEDED` to `DELIVERED`.

---

## 3. Endpoint Specifications

### 3.1 Register a Provider Shard — `POST /v1/shards`

Registers and encrypts a customer-owned provider API key with capability evidence.

**Request Body ([`ShardRegistrationRequest`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L131-L141))**:
```json
{
  "shard_id": "shard_a1_openai",
  "provider": "openai",
  "api_key": "sk-openai-tenant-a-secret",
  "max_concurrency": 4,
  "model_evidence": [
    {
      "model_id": "gpt-4o",
      "capabilities": ["reasoning", "low_latency", "tools_and_code", "streaming"],
      "verified_at": "2026-11-07T02:00:00Z",
      "expires_at": null
    }
  ],
  "provider_config": {
    "org": "org-heav3ns"
  }
}
```

**Response (`201 Created`)**:
Returns the [`Shard`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L76-L88) JSON with `credential.nonce_hex` and `credential.ciphertext_hex` automatically omitted (`#[serde(skip_serializing)]`), exposing only `{"revision": 1}`.

---

### 3.2 List Tenant Shards — `GET /v1/shards`

Returns `200 OK` with a JSON array of all `Shard` objects owned by the authenticated tenant.

---

### 3.3 Register a Workload Pool — `POST /v1/pools`

Creates or updates a workload pool referencing one or more tenant-owned shards.

**Request Body ([`PoolRegistrationRequest`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L148-L160))**:
```json
{
  "pool_id": "pool_reasoning",
  "name": "Reasoning Pool",
  "required_capabilities": ["reasoning"],
  "supported_models": ["gpt-4o", "claude-3-7-sonnet"],
  "shard_ids": ["shard_a1_openai", "shard_a2_anthropic"],
  "policy": "LeastLoaded",
  "max_pool_concurrency": 8
}
```

**Response (`201 Created`)**: Returns the registered [`WorkloadPool`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/pool.rs#L28-L37).

---

### 3.4 List Tenant Workload Pools — `GET /v1/pools`

Returns `200 OK` with a JSON array of all `WorkloadPool` objects owned by the authenticated tenant.

---

### 3.5 Submit an Execution Run — `POST /v1/runs`

Validates, routes, reserves a shard lease, commits the transactional outbox, and dispatches the run.

**Headers**:
- `Authorization: Bearer <tenant-token>`
- `Idempotency-Key: <unique-key>` *(Optional, recommended for duplicate submission protection)*

**Request Body ([`RunSubmissionRequest`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L171-L182))**:
```json
{
  "model": "gpt-4o",
  "provider": "openai",
  "pool_id": null,
  "required_capabilities": ["reasoning"],
  "input": [
    {
      "role": "user",
      "content": "Explain distributed execution."
    }
  ],
  "stream": true
}
```

**Response (`202 Accepted` — [`RunSubmissionResponse`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L185-L192))**:
```json
{
  "run_id": "run_019a...",
  "status": "accepted",
  "run_status": "DISPATCHED",
  "status_url": "/v1/runs/run_019a...",
  "events_url": "/v1/runs/run_019a.../events",
  "result_url": "/v1/runs/run_019a.../result"
}
```

---

### 3.6 List Tenant Execution Runs — `GET /v1/runs`

Returns `200 OK` with a chronologically sorted JSON array of [`ExecutionRun`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L102-L119) records owned by the tenant.

---

### 3.7 Get Execution Run Status — `GET /v1/runs/:run_id`

Returns `200 OK` with the current [`ExecutionRun`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L102-L119) state, including `status`, `pool_id`, `shard_id`, `lease_id`, `attempt_id`, `result_manifest_key`, `usage`, and timestamps.

---

### 3.8 Stream / Replay Execution Events — `GET /v1/runs/:run_id/events`

Returns `200 OK` with `Content-Type: text/event-stream`.

**Headers**:
- `Last-Event-ID: <u64>` *(Optional: replays only events with `id > Last-Event-ID`)*

**Example SSE Output**:
```text
id: 1
event: run.started
data: {"run_id":"run_019a..."}

id: 2
event: response.delta
data: {"text":"[OpenAI:gpt-4o] Normalized response to: "}

id: 3
event: response.delta
data: {"text":"Explain distributed execution."}

id: 4
event: run.completed
data: {"result_url":"/v1/runs/run_019a.../result"}
```

---

### 3.9 Retrieve Final Normalized Result — `GET /v1/runs/:run_id/result`

Fetches `tenants/{tenant_id}/runs/{run_id}/result.json` from R2 and transitions the run status from `SUCCEEDED` to `DELIVERED`.

**Response (`200 OK` — [`NormalizedResult`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L203-L213))**:
```json
{
  "run_id": "run_019a...",
  "tenant_id": "tenant_A",
  "provider": "openai",
  "model": "gpt-4o",
  "shard_id": "shard_a1_openai",
  "output_text": "[OpenAI:gpt-4o] Normalized response to: Explain distributed execution.",
  "tool_calls": [],
  "usage": {
    "prompt_tokens": 8,
    "completion_tokens": 21,
    "total_tokens": 29
  },
  "completed_at": "2026-11-07T02:01:00Z"
}
```

---

### 3.10 Retrieve R2 Result Manifest — `GET /v1/runs/:run_id/manifest`

Returns `200 OK` with the cryptographic [`ResultManifest`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L216-L229), including `input_checksum_sha256`, `result_checksum_sha256`, and ordered `event_segment_keys`.

---

### 3.11 Retrieve Tenant Usage Attribution — `GET /v1/usage`

Returns `200 OK` with a JSON array of [`AttributionRecord`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/run.rs#L88-L98) entries (`attribution_id`, `tenant_id`, `run_id`, `pool_id`, `shard_id`, `provider`, `model`, `usage`, `recorded_at`).

---

## 4. Error Code Mapping (`map_error` in `src/api.rs`)

| `FabricError` Variant | HTTP Status | Error `code` | Typical Cause |
| :--- | :---: | :--- | :--- |
| `BadRequest(_)` | `400 Bad Request` | `bad_request` | Empty `model`, empty `input`, or invalid identifier format |
| `Unauthorized` | `401 Unauthorized` | `unauthorized` | Missing/invalid Bearer token or revoked shard credential decryption |
| `CrossTenantAccess { .. }` | `403 Forbidden` | `cross_tenant_forbidden` | Accessing or colliding with another tenant's shard, pool, run, or result |
| `ShardNotFound` / `PoolNotFound` / `RunNotFound` / `ArtifactNotFound` | `404 Not Found` | `not_found` | Requested resource or R2 object key does not exist |
| `DuplicateExecutionClaim` | `409 Conflict` | `duplicate_claim` | Duplicate queue execution claim on an already-claimed run |
| `InvalidStateTransition` | `409 Conflict` | `invalid_transition` | Illegal `RunStatus` transition (e.g., reconciling a non-`UNKNOWN` run) |
| `UnsupportedCapability` | `422 Unprocessable Entity` | `unsupported_capability` | No shard in candidate pools supports the requested model + fresh capabilities |
| `ProviderError { rate_limited: true, .. }` | `429 Too Many Requests` | `provider_rate_limited` | Upstream provider returned HTTP 429; shard placed into cooldown |
| `EncryptionError(_)` | `500 Internal Server Error` | `encryption_error` | AEAD tag mismatch, empty key encryption attempt, or corrupted ciphertext |
| `ProviderError { rate_limited: false, .. }` | `502 Bad Gateway` | `provider_error` | Upstream provider timeout (`UNKNOWN`) or 5xx error (`FAILED`) |
| `NoAvailableCapacity` | `503 Service Unavailable` | `no_available_capacity` | Capability matched, but all eligible shards are in cooldown, revoked, or at `max_concurrency` |

