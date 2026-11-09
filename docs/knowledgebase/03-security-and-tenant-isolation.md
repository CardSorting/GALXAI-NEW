<!-- [LAYER: PLUMBING] -->

# KB-03: Security, Cryptography & Tenant Isolation

## 1. Zero-Trust Multi-Tenant Threat Model

Because `galxai` operates on **customer-supplied API keys (BYOK)** and persists sensitive prompts and model outputs, the architecture enforces five non-negotiable security invariants:

1. **No Shared Credential Pools**: A shard is permanently bound to its registering `tenant_id`. Cross-tenant shard registration or pool binding fails immediately with `FabricError::CrossTenantAccess` (`HTTP 403 Forbidden`).
2. **Per-Tenant Cryptographic Key Isolation**: Even if two tenants encrypt the exact same API key string, their encryption keys, nonces, and Additional Authenticated Data (`AAD`) are cryptographically distinct.
3. **Zero Plaintext Persistence or Serialization**: Plaintext API keys are encrypted before entering `D1Ledger`, never placed on `DispatchQueue`, and redacted (`#[serde(skip_serializing)]`) on `EncryptedCredential` / `EncryptedEnvelope` so `GET /v1/shards` never leaks `ciphertext_hex` or `nonce_hex`.
4. **Revocation Immediately Blocks Execution**: Calling `revoke_shard` sets `ShardAvailability::Revoked`, preventing both new lease acquisitions and `decrypt_authorized_credential` calls by queued runs.
5. **Tenant-Scoped Storage & Replay**: Every D1 lookup, SSE stream replay, and R2 artifact retrieval validates `tenant_id` ownership before returning data.

---

## 2. Cryptographic Architecture (`src/crypto.rs` & `src/plumbing/crypto.rs`)

### 2.1 Master Secret & Per-Tenant Key Derivation

Workers Secrets injects a platform root phrase into [`CredentialVault::new(secret_phrase)`](file:///Users/bozoegg/Desktop/GALXAI/src/crypto.rs#L16-L23) / [`AesGcmVault::new(secret_phrase)`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/crypto.rs#L40-L47):

$$\text{master\_secret} = \text{SHA-256}(\text{secret\_phrase})$$

For each tenant, a dedicated 256-bit key is derived via domain-separated hashing:

$$K_{\text{tenant}} = \text{SHA-256}(\text{master\_secret} \parallel \texttt{":tenant\_key:"} \parallel \text{tenant\_id})$$

### 2.2 Unique Nonce Generation (Preventing AES-GCM Nonce Reuse)

In `AES-256-GCM`, reusing a 96-bit `(key, nonce)` pair catastrophically compromises confidentiality and authenticity. `generate_nonce` mixes fresh `UUIDv4` CSPRNG entropy with the tenant, shard, and revision context:

$$N_{96} = \text{SHA-256}(\text{master\_secret} \parallel \texttt{":nonce:"} \parallel \text{UUIDv4} \parallel \texttt{":"} \parallel \text{tenant\_id} \parallel \texttt{":"} \parallel \text{shard\_id} \parallel \texttt{":"} \parallel \text{revision}_{\text{BE}})[0..12]$$

This guarantees that even if `encrypt` is invoked twice for the same `(tenant_id, shard_id, revision)`, the resulting 12-byte nonces are distinct (verified by `test_15_edge_cases_validation_revocation_rotation_and_outbox_recovery` in [`tests/acceptance.rs`](file:///Users/bozoegg/Desktop/GALXAI/tests/acceptance.rs#L1234-L1240)).

### 2.3 Additional Authenticated Data (AAD) Context Binding

Every encryption and decryption operation binds the ciphertext to its exact ownership and revision metadata via AEAD `Payload`:

$$\text{AAD} = \texttt{"tenant="} \parallel \text{tenant\_id} \parallel \texttt{";shard="} \parallel \text{shard\_id} \parallel \texttt{";rev="} \parallel \text{revision}$$

If an attacker or buggy caller attempts to:
- Decrypt `tenant_A`'s `EncryptedCredential` under `tenant_B`,
- Copy `EncryptedCredential` from `shard_a1` to `shard_a2`, or
- Tamper with `credential.revision`,

the AES-256-GCM authentication tag check fails in hardware/software and returns `FabricError::EncryptionError("authenticated decryption failed (tampered ciphertext or cross-tenant key mismatch)")`.

---

## 3. Credential Lifecycle Operations

| Operation | Method | Security Behavior |
| :--- | :--- | :--- |
| **Register Shard** | [`ShardRegistry::register_shard`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L26-L58) | Rejects empty/whitespace keys; encrypts at `revision = 1`; checks `D1Ledger` to block cross-tenant `shard_id` collision. |
| **Rotate Credential** | [`ShardRegistry::rotate_credential`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L60-L73) | Verifies tenant ownership; increments `revision = old_revision + 1`; generates fresh UUIDv4-salted nonce and new AAD tag. |
| **Revoke Shard** | [`ShardRegistry::revoke_shard`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L89-L94) | Sets `availability = ShardAvailability::Revoked`. Blocks future leases and immediately causes `decrypt_authorized_credential` to return `FabricError::Unauthorized`. |
| **Authorized Decrypt** | [`ShardRegistry::decrypt_authorized_credential`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs#L96-L106) | Invoked **only** by the runner worker after `claim_execution`. Checks tenant ownership, verifies `availability != Revoked`, and verifies AEAD tag. |

---

## 4. Defense-in-Depth Across All Planes

```mermaid
flowchart LR
    Req["HTTP Request (Authorization: Bearer <token>)"] --> Auth["D1Ledger::authenticate_token"]
    Auth -->|"Resolved tenant_id"| Gate1["Layer 1: D1Ledger Tenant Ownership Check"]
    Gate1 --> Gate2["Layer 2: PoolCoordinatorDO self.tenant_id Check"]
    Gate2 --> Gate3["Layer 3: AesGcmVault Per-Tenant Key + AAD Verification"]
    Gate3 --> Gate4["Layer 4: R2ObjectStore Key Prefix & Payload tenant_id Check"]
```

- **Constant-Time Token Comparison**: [`plumbing::crypto::constant_time_eq`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/crypto.rs#L164-L173) prevents timing side-channel attacks when comparing secret byte slices.
- **R2 Double-Verification**: [`R2ObjectStore::load_result`](file:///Users/bozoegg/Desktop/GALXAI/src/storage.rs#L176-L192) and [`R2ObjectStore::load_manifest`](file:///Users/bozoegg/Desktop/GALXAI/src/storage.rs#L194-L210) not only construct the path under `tenants/{tenant_id}/runs/{run_id}/...` but also deserialize the artifact and verify `artifact.tenant_id == tenant_id`.

