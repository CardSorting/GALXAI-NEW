<!-- [LAYER: UI] -->

# ADR-0003: Tenant-Bound `AES-256-GCM` Credential Encryption with AAD

- **Status**: Accepted
- **Date**: 2026-11-07
- **Implementation**: [`src/plumbing/crypto.rs`](../../src/plumbing/crypto.rs), [`src/crypto.rs`](../../src/crypto.rs), [`src/federation.rs`](../../src/federation.rs)

---

## Status

Accepted. Revisit this decision if its stated constraints or assumptions change.

**Implementation boundary:** The Rust code implements tenant-derived AES-256-GCM encryption and AAD checks, but credentials are held by the local in-memory ledger and demo setup uses sample secret material. There is no deployed secret manager or production key-rotation process; these tests are not a security certification.

## Context

For a BYOK tenant model, provider API keys (`sk-...`) are sensitive. Storing plaintext keys or encrypting credentials without tenant and object context binding creates risks:
- A SQL/storage projection bug in D1 could swap `EncryptedCredential` blobs between `tenant_A` and `tenant_B` ("confused deputy" attack).
- Deterministic nonce derivation from `(tenant_id, shard_id, revision)` alone would reuse a `(key, nonce)` pair if a key is re-encrypted at the same revision.
- Serializing `Shard` structs to JSON management endpoints (`GET /v1/shards`) could inadvertently expose raw ciphertexts and nonces to API clients.

---

## Decision

1. **Per-Tenant Key Derivation**:
   - The `AesGcmVault` receives a root `master_secret` in process; production secret injection is not implemented here.
   - [`AesGcmVault::derive_tenant_key`](../../src/plumbing/crypto.rs#L49-L58) derives a unique 256-bit key per tenant: `SHA-256(master_secret || ":tenant_key:" || tenant_id)`.
2. **UUIDv4-Salted Nonce Generation**:
   - [`AesGcmVault::generate_nonce`](../../src/plumbing/crypto.rs#L60-L75) hashes `master_secret || ":nonce:" || Uuid::new_v4() || ":" || tenant_id || ":" || shard_id || ":" || revision.to_be_bytes()` and takes the first 12 bytes (`96 bits`). UUIDv4-derived entropy makes collision unlikely but cannot guarantee uniqueness mathematically.
3. **Additional Authenticated Data (AAD) Binding**:
   - Both encryption and decryption pass `aad = format!("tenant={tenant_id};shard={shard_id};rev={revision}")` into the `AES-256-GCM` `Payload`.
   - Any mismatch in `tenant_id`, `shard_id`, or `revision` causes authenticated decryption to fail immediately.
4. **Serde Redaction on External Serialization**:
   - [`EncryptedEnvelope`](../../src/plumbing/crypto.rs#L25-L31) / [`EncryptedCredential`](../../src/domain/shard.rs#L9) marks `nonce_hex` and `ciphertext_hex` with `#[serde(skip_serializing)]`, so external JSON responses include only `{"revision": <u32>}`.

---

## Consequences

- **Positive**:
  - Cryptographic enforcement of tenant boundaries even if storage-layer checks are bypassed (verified in `test_12_strict_tenant_isolation_boundary`).
  - Tests verify fresh nonce values across repeated local encryptions and AAD rejection for mismatched context; production key/nonce lifecycle still needs review.
  - Serialization redacts ciphertext fields in the modeled shard response. This is not a deployed API exposure assessment.
- **Negative / Trade-offs**:
  - Rotating the root `master_secret` requires re-encrypting credentials held by any persistent adapter; the current in-memory model does not implement operational key rotation.

## Verification

The decision is covered by `cargo test` (test_12_strict_tenant_isolation_boundary and test_15_edge_cases_validation_revocation_rotation_and_outbox_recovery) and the applicable architecture checks. Run `npm run verify` before changing this decision or its implementation.
