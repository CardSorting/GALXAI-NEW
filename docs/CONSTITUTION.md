<!-- [LAYER: DOMAIN] -->
# The Sovereign Constitution of the HEAV3NS Federated Inference Fabric

This document defines the immutable laws of structural integrity, spatial sovereignty, and governed agentic execution for **GALXAI (HEAV3NS Fabric)**. It serves as the final arbiter of architectural truth across the repository.

---

## I. The Law of Purity (Domain & Plumbing Sovereignty)
The **`DOMAIN`** layer is the core system of truth; the **`PLUMBING`** layer is its stateless foundation.
- **Rule**: Direct imports of concrete infrastructure, raw I/O, or UI in the `DOMAIN` layer are strictly forbidden. `PLUMBING` modules must have zero upward imports (`domain`, `core`, `infrastructure`, `ui`) and zero mutable module-scope state.
- **Enforcement**: Zero-tolerance blocking (`SPI-206`, `SPI-205`) on any Domain or Plumbing boundary leak.

## II. The Law of Contractual Identity (Dependency Inversion)
Modules shall depend upon abstractions, not concretions.
- **Rule**: When `CORE` orchestrators depend on `INFRASTRUCTURE` capabilities (`D1Ledger`, `R2ObjectStore`, `CredentialVault`, `ProviderAdapterRegistry`), they bind exclusively to formal `I<ClassName>` contracts defined in `src/domain/interfaces/` (`ID1Ledger`, `IR2ObjectStore`, `ICredentialVault`, `IProviderAdapterRegistry`).
- **Enforcement**: Cross-zone concrete coupling is flagged (`SPI-107`, `SPI-206`) and diagnosed by `SpiderEngine`.

## III. The Law of Human Intent (Auditable Escape Hatches)
The Human Architect is the ultimate authority over edge-case system boundaries.
- **Rule**: Legitimate architectural exceptions (such as test harnesses or aggregated DTO bundles) may be documented using explicit inline directives (`@joyzoning-bypass <reason>`, `@sovereign-ignore <rule-id>`).
- **Protocol**: These directives neutralize hard locks while recording an explicit, auditable exception in the forensic report (`bypasses[]`), shifting enforcement from an opaque block to a transparent, reviewable decision.

## IV. The Law of Structural & Cryptographic Truth
The substrate must mirror physical reality with mathematical fidelity.
- **Rule**: Pure cryptographic nonces, tenant-derived `AES-256-GCM` encryption, SHA-256 result manifests, and single-pass lexical scanning ensure that only verifiably correct, attributable inferences settle.
- **Enforcement**: Corrupted CAS segments, mismatched tenant tokens, and rate-limit thrashing are intercepted before they compromise tenant isolation.

## V. The Law of Proof-Before-Mutation
High-velocity autonomous execution must be governed by causal proof and bounded memory.
- **Rule**: Ambiguous in-flight executions never trigger blind retries (`ADR-0005: Unknown Run State`). Stalled or timed-out runs transition to `UNKNOWN` until reconciled via transactional outbox proofs and ledger commits.
- **Enforcement**: `HeavensFabric` and `JoyRideCache` enforce execution leases, bounded failure histories (`MAX_SHARD_FAILURE_HISTORY`), and poison-resilient shared state (`SharedState<T>`).

