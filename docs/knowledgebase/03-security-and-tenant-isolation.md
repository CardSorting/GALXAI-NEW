<!-- [LAYER: UI] -->

# KB-03: Security, Cryptography & Tenant Isolation

> **Implementation boundary:** This article describes security properties implemented and tested in the local Rust model. It is not a production security assessment. The ledger and artifact store are in-memory; the provider adapter is simulated; no Cloudflare deployment, external KMS, secret manager, or live provider integration is present.

## 1. Tenant-Isolation Controls in the Local Model

Because `galxai` operates on **customer-supplied API keys (BYOK)** and persists sensitive prompts and model outputs, the architecture enforces five non-negotiable security invariants:

1. **No Shared Credential Pools**: A shard is permanently bound to its registering `tenant_id`. Cross-tenant shard registration or pool binding fails immediately with `FabricError::CrossTenantAccess` (`HTTP 403 Forbidden`).
2. **Per-Tenant Cryptographic Key Isolation**: Even if two tenants encrypt the exact same API key string, their encryption keys, nonces, and Additional Authenticated Data (`AAD`) are cryptographically distinct.
3. **Credential Envelope Handling**: The shard model stores an encrypted credential envelope rather than the submitted key; queue messages contain run references, not credentials; and serde redacts ciphertext fields from the modeled shard response. The tenant bearer-token map and all state are still in process memory.
4. **Revocation Immediately Blocks Execution**: Calling `revoke_shard` sets `ShardAvailability::Revoked`, preventing both new lease acquisitions and `decrypt_authorized_credential` calls by queued runs.
5. **Tenant-Scoped Access Checks**: Ledger lookups, event replay, and artifact retrieval validate `tenant_id` ownership in the local model.

---

## 2. Cryptographic Architecture (`src/crypto.rs` & `src/plumbing/crypto.rs`)

### 2.1 Master Secret & Per-Tenant Key Derivation

The local composition passes a root phrase to [`CredentialVault::new(secret_phrase)`](../../src/crypto.rs#L16-L23) / [`AesGcmVault::new(secret_phrase)`](../../src/plumbing/crypto.rs#L40-L47). No external secret injection is configured:

$$\text{master\_secret} = \text{SHA-256}(\text{secret\_phrase})$$

For each tenant, a dedicated 256-bit key is derived via domain-separated hashing:

$$K_{\text{tenant}} = \text{SHA-256}(\text{master\_secret} \parallel \texttt{":tenant\_key:"} \parallel \text{tenant\_id})$$

### 2.2 Unique Nonce Generation (Preventing AES-GCM Nonce Reuse)

In `AES-256-GCM`, reusing a 96-bit `(key, nonce)` pair catastrophically compromises confidentiality and authenticity. `generate_nonce` mixes fresh `UUIDv4` CSPRNG entropy with the tenant, shard, and revision context:

$$N_{96} = \text{SHA-256}(\text{master\_secret} \parallel \texttt{":nonce:"} \parallel \text{UUIDv4} \parallel \texttt{":"} \parallel \text{tenant\_id} \parallel \texttt{":"} \parallel \text{shard\_id} \parallel \texttt{":"} \parallel \text{revision}_{\text{BE}})[0..12]$$

UUIDv4 input makes nonce collision extremely unlikely for ordinary test volumes, but randomness does not mathematically guarantee uniqueness. The test verifies fresh nonces across repeated encryptions; production key/nonce lifecycle and platform-secret management still require independent review (`test_15_edge_cases_validation_revocation_rotation_and_outbox_recovery` in [`tests/acceptance.rs`](../../tests/acceptance.rs#L1234-L1240)).

### 2.3 Additional Authenticated Data (AAD) Context Binding

Every encryption and decryption operation binds the ciphertext to its exact ownership and revision metadata via AEAD `Payload`:

$$\text{AAD} = \texttt{"tenant="} \parallel \text{tenant\_id} \parallel \texttt{";shard="} \parallel \text{shard\_id} \parallel \texttt{";rev="} \parallel \text{revision}$$

If a buggy caller attempts to:
- Decrypt `tenant_A`'s `EncryptedCredential` under `tenant_B`,
- Copy `EncryptedCredential` from `shard_a1` to `shard_a2`, or
- Tamper with `credential.revision`,

the AES-256-GCM authentication check in the local implementation fails and returns `FabricError::EncryptionError`.

---

## 3. Credential Lifecycle Operations

| Operation | Method | Security Behavior |
| :--- | :--- | :--- |
| **Register Shard** | [`ShardRegistry::register_shard`](../../src/federation.rs#L26-L58) | Rejects empty/whitespace keys; encrypts at `revision = 1`; checks `D1Ledger` to block cross-tenant `shard_id` collision. |
| **Rotate Credential** | [`ShardRegistry::rotate_credential`](../../src/federation.rs#L60-L73) | Verifies tenant ownership; increments `revision = old_revision + 1`; generates fresh UUIDv4-salted nonce and new AAD tag. |
| **Revoke Shard** | [`ShardRegistry::revoke_shard`](../../src/federation.rs#L89-L94) | Sets `availability = ShardAvailability::Revoked` in the local model. Blocks subsequent modeled leases and authorized decryption. |
| **Authorized Decrypt** | [`ShardRegistry::decrypt_authorized_credential`](../../src/federation.rs#L96-L106) | Invoked **only** by the runner worker after `claim_execution`. Checks tenant ownership, verifies `availability != Revoked`, and verifies AEAD tag. |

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

- **Constant-Time Token Comparison**: [`plumbing::crypto::constant_time_eq`](../../src/plumbing/crypto.rs#L164-L173) prevents timing side-channel attacks when comparing secret byte slices, and [`register_tenant_token`](../../src/ledger.rs) blocks cross-tenant bearer reassignment while [`map_error`](../../src/api.rs) redacts foreign `actual` tenant IDs from HTTP error payloads.
- **Tenant-Scoped Artifact Checks**: [`R2ObjectStore::load_result`](../../src/storage.rs) and [`R2ObjectStore::load_manifest`](../../src/storage.rs) validate the tenant prefix and artifact ownership, while [`cas_store.rs`](../../src/infrastructure/cas_store.rs) verifies SHA-256 digests on read.
- **SSRF, XSS & Frame-Allocation Protections**: [`validate_provider_endpoint`](../../src/providers.rs) and [`validate_product_media_url`](../../src/domain/cms/product_contracts.rs) block IPv4-mapped IPv6 (`::ffff:127.0.0.1`), ULA (`fc00::/7`), link-local (`fe80::/10`), CGNAT (`100.64.0.0/10`), integer/hex IPv4 literals, userinfo (`@`), and `.local` hosts; [`sanitize_rich_text_html`](../../src/domain/cms/product_contracts.rs) blocks SVG/MathML/details/form/style/`srcdoc`/inline `on*=` handlers; and [`distributed.rs`](../../src/infrastructure/distributed.rs) bounds RESP2 bulk payloads (`16 MiB`) and arrays (`65,536`).

The demo root secret in [`src/main.rs`](../../src/main.rs) is sample material, not deployment configuration. A real deployment would need a managed secret source, reviewed key derivation and rotation, operational access controls, and external security assessment.

