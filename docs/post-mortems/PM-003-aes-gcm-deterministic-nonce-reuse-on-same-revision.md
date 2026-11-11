<!-- [LAYER: UI] -->

# PM-003: `AES-256-GCM` Deterministic Nonce Reuse Risk on Identical Revisions

- **Incident ID**: PM-003
- **Severity**: SEV-1 (Cryptographic Confidentiality & Authenticity Vulnerability)
- **Status**: Resolved & Verified by Automated Regression Test
- **Related ADR**: [ADR-0003](../adr/ADR-0003-tenant-bound-aead-credential-encryption.md)
- **Related Playbook**: [PB-002](../playbooks/PB-002-shard-credential-rotation-and-emergency-revocation.md)

---

## Summary

During security review of the `CredentialVault` (`AES-256-GCM`), we analyzed what happens if a tenant re-registers a shard with the same `(tenant_id, shard_id)` at `revision = 1` with a different API key, or if `vault.encrypt(tenant_id, shard_id, 1, ...)` is called twice. If the 12-byte GCM nonce were derived purely deterministically from `SHA-256(master_secret || tenant_id || shard_id || revision)`, encrypting two different plaintexts under the same tenant key and revision would reuse the exact same `(key, nonce)` pair—a catastrophic `AES-GCM` failure mode (`C1 XOR C2 = P1 XOR P2` and GHASH authentication key recovery).

---

## Root cause

`AES-256-GCM` requires that a 96-bit nonce (`12 bytes`) **never** be reused with the same 256-bit key across two distinct encryption invocations. Relying solely on a revision counter `(tenant_id, shard_id, revision)` assumes that `(tenant_id, shard_id, revision)` is globally unique across all calls to `encrypt`, which is violated whenever a shard is overwritten via `register_shard` (which starts at `revision = 1`) or during direct `CredentialVault::encrypt` calls.

Additionally, serializing `EncryptedCredential` directly in `GET /v1/shards` responses would expose `nonce_hex` and `ciphertext_hex` to external callers unnecessarily.

---

## 3. Engineering Resolution

1. **Cryptographically Random UUIDv4 Entropy in `generate_nonce`**:
   - Both [`CredentialVault::generate_nonce`](../../src/crypto.rs#L36-L51) and [`AesGcmVault::generate_nonce`](../../src/plumbing/crypto.rs#L60-L75) mix `Uuid::new_v4().as_bytes()` (122 bits of OS CSPRNG entropy) into the SHA-256 nonce derivation alongside `master_secret`, `tenant_id`, `shard_id`, and `revision`:
     ```rust
     hasher.update(self.master_secret);
     hasher.update(b":nonce:");
     hasher.update(Uuid::new_v4().as_bytes());
     ```
2. **Additional Authenticated Data (AAD) Enforcement**:
   - Every ciphertext is authenticated against `aad = format!("tenant={tenant_id};shard={shard_id};rev={revision}")`.
3. **JSON Response Redaction (`#[serde(skip_serializing)]`)**:
   - `nonce_hex` and `ciphertext_hex` are annotated with `#[serde(skip_serializing)]` on `EncryptedCredential` / `EncryptedEnvelope`, ensuring `GET /v1/shards` only serializes `{"revision": <u32>}`.

---

## Action items

- [x] Generate a fresh nonce for each encryption and authenticate tenant, shard, and revision context.
- [ ] Validate the relevant invariant with production telemetry before describing it as a production outcome. Current repository evidence is test or simulation evidence.

## Lessons learned

- Deterministic context binding does not make nonce reuse safe for AES-GCM.
- Keep incident records linked to an operator procedure and regression evidence.

## 4. Verification

- Nonce uniqueness at identical `(tenant_id, shard_id, revision)` is explicitly tested in [`test_15_edge_cases_validation_revocation_rotation_and_outbox_recovery`](../../tests/acceptance.rs#L1234-L1240):
  ```rust
  let enc1 = vault.encrypt("tenant_A", "shard_x", 1, "secret-1").unwrap();
  let enc2 = vault.encrypt("tenant_A", "shard_x", 1, "secret-2").unwrap();
  assert_ne!(enc1.nonce_hex, enc2.nonce_hex);
  ```
- Ciphertext/nonce redaction in `GET /v1/shards` is verified in [`test_17_management_http_api_shards_pools_and_run_history`](../../tests/acceptance.rs#L1533-L1535).

