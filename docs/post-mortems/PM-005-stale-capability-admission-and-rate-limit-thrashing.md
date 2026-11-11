<!-- [LAYER: UI] -->

# PM-005: Stale Capability Evidence Admission & HTTP 429 Rate-Limit Thrashing

- **Incident ID**: PM-005
- **Severity**: SEV-2 (Routing Degradation & Cascading 429 Failures)
- **Status**: Resolved & Verified by Automated Regression Test
- **Related ADR**: [ADR-0001](../adr/ADR-0001-federated-byok-shard-and-pool-architecture.md)
- **Related Playbook**: [PB-003](../playbooks/PB-003-handling-provider-rate-limits-and-pool-exhaustion.md)

---

## Summary

Two routing anomalies were observed in multi-shard pools:
1. **Stale Capability Admission**: A shard with expired model access (`ModelEvidence.expires_at < now`, e.g., deprecated `gpt-4-legacy` or revoked beta tier) continued to be selected by the pool router if only model ID presence was checked.
2. **429 Rate-Limit Thrashing**: When `shard_a1` encountered an upstream `429 Too Many Requests` error, releasing its lease caused `shard_a1`'s `active_leases.len()` to drop back to `0`. Under `SelectionPolicy::LeastLoaded`, the very next request immediately selected `shard_a1` again instead of failing over to healthy `shard_a2`.

---

## Root cause

1. **Static Capability Assumption**: Model availability on customer API keys changes over time (tier downgrades, model deprecations, organization policy changes). Checking `model_evidence.contains_key(model)` without checking `evidence.is_fresh_at(now)` violates GALXAI ADR-0126.
2. **Missing Cooldown State Transition on 429**: Releasing a concurrency lease after a `429` makes the shard appear "least loaded" unless the shard is simultaneously placed into a timed `ShardAvailability::Cooldown` state.

---

## 3. Engineering Resolution

1. **Strict Capability Freshness Gate**:
   - [`ModelEvidence::is_fresh_at(now)`](../../src/domain/shard.rs#L51-L56) verifies `now < exp` whenever `expires_at` is `Some(exp)`.
   - [`Shard::supports`](../../src/domain/shard.rs#L90-L100) returns `false` if `!evidence.is_fresh_at(now)`.
2. **Automatic Shard & Pool Cooldown on Rate Limit**:
   - When `execute_queued_run` catches `FabricError::ProviderError { rate_limited: true, .. }`, it invokes [`PoolCoordinatorDO::report_shard_rate_limit(tenant_id, &shard_id, 60, &message, false)`](../../src/federation.rs#L274-L306).
   - This records a `FailureRecord { was_rate_limit: true, .. }`, sets `coord.pool_shard_cooldowns[shard_id] = now + 60s`, and transitions `shard.availability = ShardAvailability::Cooldown` with `shard.cooldown_until = Some(until)`.
   - Subsequent `acquire_lease` calls automatically skip `shard_a1` until `now >= until` and route to healthy `shard_a2`.

---

## Action items

- [x] Check evidence freshness at admission and apply cooldown after provider rate limiting.
- [ ] Validate the relevant invariant with production telemetry before describing it as a production outcome. Current repository evidence is test or simulation evidence.

## Lessons learned

- Capability eligibility and temporary load are different signals and must lead to different outcomes.
- Keep incident records linked to an operator procedure and regression evidence.

## 4. Verification

- Expired capability rejection is verified in [`test_04_unsupported_model_or_expired_evidence_rejected`](../../tests/acceptance.rs#L313-L393).
- Rate-limit cooldown and automatic failover to a healthy shard are verified in [`test_05_provider_rate_limit_triggers_shard_cooldown`](../../tests/acceptance.rs#L397-L508).

