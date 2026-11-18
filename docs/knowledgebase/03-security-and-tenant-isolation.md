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

- **Constant-Time Token Comparison, Hashed Token Registry & Edge Spoof Defense**: [`plumbing::crypto::constant_time_eq`](../../src/plumbing/crypto.rs) compares keyed HMAC-SHA256 digests (`b"galxai-constant-time-eq-v1"`) plus length XOR with no early return to prevent length and byte-position timing leaks; `D1Ledger::register_tenant_token` and `D1Ledger::authenticate_token` ([`src/ledger.rs`](../../src/ledger.rs)) store SHA-256 prefixed digests (`sha256:`) rather than raw plaintext bearer secrets and block cross-tenant bearer reassignment while [`map_error`](../../src/api.rs) redacts foreign `actual` tenant IDs from HTTP error payloads; [`verify_internal_secret`](../../src/api.rs) gates Cloudflare edge `x-galxai-tenant-id` forwarding and `/internal/*` routes while [`cloudflare/src/worker.ts`](../../cloudflare/src/worker.ts) strips incoming `x-galxai-*` spoof headers and rejects external `/internal/*` requests; `/v1/runs/:run_id/manifest` enforces `get_run_for_tenant` ownership, `/v1/cache/stats` isolates per-tenant entries via [`joyride_stats_for_tenant`](../../src/execution.rs), `/v1/cms/sites/:slug/admin` enforces owner Bearer or staff portal RBAC, `/auth/register` ignores client-supplied `x-galxai-role-id` privilege-escalation headers, and CMS product/customer/catalog-quality endpoints audit RBAC denials.
- **Tenant-Scoped Artifact & Disk CAS Checks**: [`R2ObjectStore::load_result`](../../src/storage.rs) and [`R2ObjectStore::load_manifest`](../../src/storage.rs) validate the tenant prefix and artifact ownership, while [`cas_store.rs`](../../src/infrastructure/cas_store.rs) verifies SHA-256 digests on read and protects `input.json`/`result.json` hashes + on-disk `manifest.json` references during CAS GC so disk-persisted artifacts cannot be swept prematurely.
- **Self-Service Platform Auth, RBAC & Audit Trail ([`src/domain/auth/`](../../src/domain/auth/mod.rs), [`src/infrastructure/ledger_auth.rs`](../../src/infrastructure/ledger_auth.rs), [`src/ui/auth_api.rs`](../../src/ui/auth_api.rs), [`cloudflare/src/worker_auth_routes.ts`](../../cloudflare/src/worker_auth_routes.ts))**: Platform account signup and login hash passwords with OWASP Argon2id on the Rust server (and PBKDF2-SHA256 with `100,000` iterations at the Cloudflare Edge), reject self-service `"enterprise"` provisioning and self-service above-ceiling quota overrides with `403 Forbidden`, enforce active tenant status across login, trusted-edge headers, and Edge KV principal cache checks (evicting suspended/quarantined/terminated principals immediately), apply brute-force login lockout (`429`) and constant-time dummy verification on unknown-email lookups, enforce least-privilege route permissions via `rbac_middleware` across all 6 canonical roles (`tenant_owner`, `security_admin`, `platform_operator`, `inference_developer`, `auditor_readonly`, `service_worker` — including explicit `accounts:read`/`accounts:write` gating on CMS and `/v1/isolation/*` routes), block privilege escalation to `tenant_owner`, immediately revoke invalidated sessions/tokens (`401`), and record denied probes to `/v1/auth/audit`. See [**KB-10**](10-end-to-end-user-journey-evaluation.md).
- **Three-Boundary Application & Installation Isolation ([`KB-11`](11-tenant-application-isolation-and-fault-domains.md), [`ADR-0009`](../adr/ADR-0009-three-boundary-tenant-application-isolation.md))**: Scopes bearer tokens (optional `application_id` / `tenant_application_id` pinning), JoyRide keys, Single-Flight coalescing, `Idempotency-Key` entries, dispatch scheduling, tenant efficiency metrics, CMS SSE/ops/presence/chat signals, Edge `portal_sess:` site bindings, Edge `cms_order_tracking_cache` tenant ownership (`REJECT-D1`), unrouted inbound email quarantine (`"__unrouted__"`), CAS storage quotas, and Studio `localStorage`/simulator namespaces across **Tenant**, **Application**, and **Tenant-Application** boundaries while enforcing fail-closed CMS state loads and auto-quarantine with monotonic `generation_epoch` fencing.
- **Storefront Order Anti-Enumeration, D1 Anti-Poisoning & Email Bridge Guards ([`worker_commerce.ts`](../../cloudflare/src/worker_commerce.ts), [`worker_email.ts`](../../cloudflare/src/worker_email.ts), [`cms_ops_email.rs`](../../src/infrastructure/cms_ops_email.rs), [`cms_ops_email_d1.rs`](../../src/infrastructure/cms_ops_email_d1.rs))**: Edge D1 tracking lookups return masked `public_view_json` for email-verified guests and uniform `404 REJECT-D1` on mismatched `order_token`/email credentials while blocking `?email=` D1 cache poisoning (`recipient_email = null` and verified `customer_email_masked` check); `POST .../ops/orders/:order_id/request-link` ignores untrusted `Origin` headers for base URL resolution, enforces per-order 60s rate limits/cooldowns, and returns uniform `202 Accepted`; and both `/internal/email/send` and `/internal/cms/ops/inbound-email` require `x-galxai-internal-secret` verified with constant-time equality plus `Message-ID` deduplication and CRLF email header sanitization.
- **SSRF, XSS, Webhook, Header Trust, Preview Sandbox & Frame-Allocation Protections**: [`validate_provider_endpoint`](../../src/infrastructure/endpoint_safety.rs) and [`validate_product_media_url`](../../src/domain/cms/product_contracts/mod.rs) preserve cleartext `http://` rejection while blocking `https://localhost`, unbracketed IPv6 literals, IPv4-mapped/IPv4-compatible IPv6 (`::ffff:127.0.0.1`, `::127.0.0.1`), full NAT64 (`64:ff9b::/32`), IPv4-translated (`::ffff:0:0/96` and `::ffff:0:0:0/96`), 6to4 (`2002::/16`), Teredo (`2001:0000::/32`), IPv6 `%` zone IDs, ULA (`fc00::/7`), link-local (`fe80::/10`), CGNAT (`100.64.0.0/10`), integer/hex/octal/shorthand IPv4 literals, backslash/control characters, userinfo (`@`), DNS-to-private resolution, and `.local`/`.internal` hosts; [`HEAV3NS-MICRO/src/infrastructure/http_provider.rs`](../../HEAV3NS-MICRO/src/infrastructure/http_provider.rs) sets `reqwest::redirect::Policy::none()` to prevent SSRF redirect bypasses; [`verify_stripe_webhook_signature`](../../src/plumbing/crypto.rs) uses `now_unix.abs_diff(ts)` so extreme timestamps cannot overflow; [`sanitize_rich_text_html`](../../src/domain/cms/product_contracts/mod.rs) (enforced across staged imports in [`cms_ops_product_imports.rs`](../../src/infrastructure/cms_ops_product_imports.rs)) decodes zero-padded up to 64-char HTML numeric/named entities before scanning and blocks dangerous tags (`<svg>`, `<math>`, `<details>`, `<form>`, `<video>`, `<audio>`, `<source>`, `<button>`, `<input>`, `<marquee>`, `<style>`) and attributes (`srcdoc`, `style=`, `on*=`, `data:image/svg`); [`safe_script_json`](../../src/plumbing/html.rs) escapes `<`, `>`, `&`, `\u{2028}`, and `\u{2029}` in inline SSR `<script>` blocks; [`preview-sandbox.ts`](../../frontend/src/lib/preview-sandbox.ts) enforces `sandbox="allow-scripts allow-forms"`, `ev.source === iframe.contentWindow`, `<\/script` escaping, and `http(s):` URL sanitization in Studio previews; SSR HTML responses emit `Content-Security-Policy`, `X-Content-Type-Options: nosniff`, `Cache-Control: private, no-store` on portals, and gate `x-forwarded-host` cleanly behind validated host headers and `GALXAI_TRUST_FORWARDED_HOST`; [`cms_chat.rs`](../../src/infrastructure/cms_chat.rs) requires `>= 16`-char visitor capability tokens checked via `constant_time_eq`, enforces `app_id` thread isolation, and clears R2/coordinator records on eviction; [`press_bridge.rs`](../../src/infrastructure/press_bridge.rs) rejects path-traversal `app_id` inputs and redacts internal metadata in `sanitize_pages_with_micro`; and [`distributed.rs`](../../src/infrastructure/distributed.rs) rejects CRLF URL injection, enforces RESP2 bulk `\r\n` framing + timeouts, and bounds bulk payloads (`16 MiB`) and arrays (`65,536`).

The demo root secret in [`src/main.rs`](../../src/main.rs) is sample material, not deployment configuration. A real deployment would need a managed secret source, reviewed key derivation and rotation, operational access controls, and external security assessment.

