<!-- [LAYER: UI] -->

# PB-002: Shard Credential Rotation & Emergency Revocation

- **Playbook ID**: PB-002
- **Related ADR / Post-Mortem**: [ADR-0003](../adr/ADR-0003-tenant-bound-aead-credential-encryption.md), [PM-003](../post-mortems/PM-003-aes-gcm-deterministic-nonce-reuse-on-same-revision.md)
- **Target Audience**: Security Operations / Tenant Administrators

---

## Triage at a glance

| Signal | Required safety invariant |
|---|---|
| A tenant requests rotation, capability evidence expires, or a credential may be compromised. | Never print or copy credentials into logs, issue reports, or shell history. |

## Remediation steps

Follow the ordered procedure in this playbook. Record the affected tenant and run identifiers, inspect persisted evidence before mutation, and stop if the provider outcome or ownership boundary is ambiguous.

## 1. Zero-Downtime Credential Rotation (`rotate_credential`)

When a tenant rotates their external provider API key (`OpenAI`, `Anthropic`, `Google`), use [`ShardRegistry::rotate_credential`](../../src/federation.rs#L60-L73) to re-encrypt the shard in place without removing the shard from any `WorkloadPool` or dropping active concurrency tracking:

```rust
let updated_shard = fabric.shard_registry.rotate_credential(
    tenant_id,
    shard_id,
    "sk-new-rotated-provider-key",
)?;

println!(
    "Rotated shard {} to credential revision {}",
    updated_shard.shard_id, updated_shard.credential.revision
);
```

### Verification Checklist
1. `updated_shard.credential.revision` incremented by `+1`.
2. New `nonce_hex` (salted with fresh UUIDv4) and `ciphertext_hex` (bound to `aad = "tenant={tenant_id};shard={shard_id};rev={revision}"`) are committed in `D1Ledger`.
3. `fabric.shard_registry.decrypt_authorized_credential(tenant_id, shard_id)` returns the new key.

---

## 2. Emergency Shard Revocation (`revoke_shard`)

If a tenant API key is suspected of compromise or unauthorized usage, revoke the shard immediately via [`ShardRegistry::revoke_shard`](../../src/federation.rs#L89-L94):

```rust
let revoked = fabric.shard_registry.revoke_shard(tenant_id, shard_id)?;
assert_eq!(revoked.availability, galxai::domain::ShardAvailability::Revoked);
```

### Immediate Effects of Revocation
1. **Control Plane Admission Blocked**: `Shard::is_available_at(now)` immediately returns `false`, so no `PoolCoordinatorDO` will issue new leases to `shard_id`.
2. **Execution Plane Decryption Blocked**: Even if a run was already queued in `DispatchQueue` with `shard_id` reserved before revocation occurred, [`ShardRegistry::decrypt_authorized_credential`](../../src/federation.rs#L96-L106) checks `if shard.availability == ShardAvailability::Revoked` and aborts execution with `FabricError::Unauthorized`, releasing the lease and marking the run `FAILED`.

---

## 3. Refreshing Expired Capability Evidence (`update_model_evidence`)

If a tenant receives `422 Unprocessable Entity` (`unsupported_capability`) because a shard's `ModelEvidence.expires_at` timestamp elapsed, refresh the capability evidence via [`ShardRegistry::update_model_evidence`](../../src/federation.rs#L75-L87):

```rust
use chrono::{Duration, Utc};
use galxai::domain::{Capability, ModelEvidence};

fabric.shard_registry.update_model_evidence(
    tenant_id,
    shard_id,
    ModelEvidence {
        model_id: "gpt-4o".to_string(),
        capabilities: [
            Capability::Reasoning,
            Capability::LowLatency,
            Capability::ToolsAndCode,
            Capability::Streaming,
        ]
        .into_iter()
        .collect(),
        verified_at: Utc::now(),
        expires_at: Some(Utc::now() + Duration::hours(24)),
    },
)?;
```

## Verification

Confirm the original symptom is absent, state and leases are consistent, and no unsafe provider attempt was added. Regression coverage: `test_15_edge_cases_validation_revocation_rotation_and_outbox_recovery` in [`tests/acceptance.rs`](../../tests/acceptance.rs).
