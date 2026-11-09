<!-- [LAYER: PLUMBING] -->

# ADR-0003: Tenant-Bound `AES-256-GCM` Credential Encryption with AAD

- **Status**: Accepted
- **Date**: 2026-11-07
- **Implementation**: [`src/plumbing/crypto.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/crypto.rs), [`src/crypto.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/crypto.rs), [`src/federation.rs`](file:///Users/bozoegg/Desktop/GALXAI/src/federation.rs)

---

## 1. Context

In a BYOK multi-tenant cloud fabric, customers entrust the platform with high-value external provider API keys (`sk-...`). Storing plaintext keys in D1 or encrypting all tenants' keys with a single static key without context binding creates unacceptable risks:
- A SQL/storage projection bug in D1 could swap `EncryptedCredential` blobs between `tenant_A` and `tenant_B` ("confused deputy" attack).
- Deterministic nonce derivation from `(tenant_id, shard_id, revision)` alone would reuse a `(key, nonce)` pair if a key is re-encrypted at the same revision.
- Serializing `Shard` structs to JSON management endpoints (`GET /v1/shards`) could inadvertently expose raw ciphertexts and nonces to API clients.

---

## 2. Decision

1. **Per-Tenant Key Derivation**:
   - Workers Secrets holds only the root `master_secret`.
   - [`AesGcmVault::derive_tenant_key`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/crypto.rs#L49-L58) derives a unique 256-bit key per tenant: `SHA-256(master_secret || ":tenant_key:" || tenant_id)`.
2. **UUIDv4-Salted Nonce Generation**:
   - [`AesGcmVault::generate_nonce`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/crypto.rs#L60-L75) hashes `master_secret || ":nonce:" || Uuid::new_v4() || ":" || tenant_id || ":" || shard_id || ":" || revision.to_be_bytes()` and takes the first 12 bytes (`96 bits`), guaranteeing nonce uniqueness across every `encrypt` call.
3. **Additional Authenticated Data (AAD) Binding**:
   - Both encryption and decryption pass `aad = format!("tenant={tenant_id};shard={shard_id};rev={revision}")` into the `AES-256-GCM` `Payload`.
   - Any mismatch in `tenant_id`, `shard_id`, or `revision` causes authenticated decryption to fail immediately.
4. **Serde Redaction on External Serialization**:
   - [`EncryptedEnvelope`](file:///Users/bozoegg/Desktop/GALXAI/src/plumbing/crypto.rs#L25-L31) / [`EncryptedCredential`](file:///Users/bozoegg/Desktop/GALXAI/src/domain/shard.rs#L9) marks `nonce_hex` and `ciphertext_hex` with `#[serde(skip_serializing)]`, so external JSON responses include only `{"revision": <u32>}`.

---

## 3. Consequences

- **Positive**:
  - Cryptographic enforcement of tenant boundaries even if storage-layer checks are bypassed (verified in `test_12_strict_tenant_isolation_boundary`).
  - Zero risk of AES-GCM nonce reuse across rotations or re-registrations.
  - Zero leakage of ciphertext material over `GET /v1/shards`.
- **Negative / Trade-offs**:
  - Rotating the platform `master_secret` requires re-encrypting stored shard credentials under the new root secret.

