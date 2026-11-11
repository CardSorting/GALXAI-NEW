<!-- [LAYER: UI] -->
# ROADMAP.md

## 1. Project Center of Gravity

**Core purpose:** Build a tenant-isolated federated inference fabric with durable execution authority, verifiable results, and explicit workload routing.

**Primary users and operators:** Engineers building the fabric, operators diagnosing execution and storage state, and reviewers evaluating its architecture and evidence.

**Canonical architecture:** Five Joyzoning layers (`DOMAIN`, `CORE`, `INFRASTRUCTURE`, `PLUMBING`, `UI`) governed by `stability.config.json`, `spider.spec.json`, and the [Constitution](docs/CONSTITUTION.md).

**Canonical workflows:** Producer-before-consumer implementation, transactional outbox recovery, explicit reconciliation of ambiguous runs, and complete verification through `npm run verify`.

**Current operational boundary:** The repository contains executable Rust code and simulated research. Its simulation results do not establish production throughput, reliability, or savings. Production integration requires a separate reviewed plan.

**What this project must not become:** A system that retries ambiguous paid requests, crosses tenant credential boundaries, weakens architectural checks to pass CI, or presents model outputs as production evidence.

---

## 2. Roadmap Health

**Status:** Engineering prototype with simulation-backed research; production readiness is not established.

**Phase:** Documentation governance, reproducibility, and production-boundary definition.

**Summary:** The repository has formal zone mappings, a strict architecture audit, acceptance coverage, and a complete documentation taxonomy. The capacity and economic findings remain simulations or assumptions and retain their reported gate failures and measurement discrepancies.

**Why this status:** [Production readiness records](docs/COMMISSION-13-PRODUCTION-READINESS.md) and [final claim validation](docs/COMMISSION-15-FINAL-CLAIM-VALIDATION.md) do not support production performance or savings claims. The current CI gate verifies code and documentation; it is not a deployment qualification.

**Primary risks:** Adapter behavior may differ from simulated behavior; reconciliation and tenant-isolation guarantees require real integration evidence; stale documentation can overstate what has been verified.

**Primary opportunity:** Convert the existing execution and capacity research into a controlled, auditable validation plan with explicit cost, latency, error, utilization, and recovery criteria.

---

## 3. Strategic Narrative

The fabric’s core promise is attributable, tenant-scoped execution that remains recoverable across client disconnects and worker failures. Architecture and documentation must make authority boundaries explicit: domain rules define policy, core coordinates it, infrastructure performs I/O, and UI presents intent and state. Research can guide the next experiment, but a model result becomes a production claim only after instrumented, independently reviewable evidence exists.

---

## 4. Now

### 1. Documentation and verification governance

- **Goal:** Keep layer tags, links, indexes, required documents, code-to-doc ownership, and release checks synchronized.
- **Evidence:** [Documentation Guide](docs/DOCS_GUIDE.md), [Code-to-Doc Map](docs/CODE_TO_DOC_MAP.md), `bin/docs-check.mjs`, and `.github/workflows/ci.yml`.
- **Status:** Implemented; the full gate remains the acceptance criterion for changes.

### 2. Preserve research provenance

- **Goal:** Keep workload, seed, profile, source outputs, and model limitations connected to every reported finding.
- **Evidence:** `docs/COMMISSION-*` records, [Commission 15 claim validation](docs/COMMISSION-15-FINAL-CLAIM-VALIDATION.md), and the selective-capacity report in `deliverables/`.
- **Status:** Continue to preserve conflicting ledger values and label modeled results explicitly.

---

## 5. Next

- **Production boundary specification:** Define required adapter contracts, secret handling, tenant isolation, observability, quotas, and rollback before any live provider or customer traffic.
- **Acceptance-suite decomposition:** Split the large acceptance suite by domain and failure family while retaining deterministic end-to-end coverage.
- **Evidence gates:** Define what data, sample size, workload mix, and review are required before claiming latency, durability, capacity, or cost outcomes.
- **Dependency governance:** Record license and security review evidence for Rust dependencies as part of a release checklist.

---

## 6. Later

- Run isolated integration exercises against non-production infrastructure after the production boundary and rollback procedure are reviewed.
- Compare instrumented provider and persistence behavior with the simulation assumptions; update the models only when differences are measured.
- Consider broader load and multi-tenant studies only after the initial integration gates pass.

---

## 7. Discovery

- Identify which simulation assumptions dominate capacity and cost estimates.
- Measure how provider throttling, shared resource limits, and persistence latency change useful completion rates under controlled conditions.
- Evaluate whether operational signals are sufficient to reconcile ambiguous requests without unsafe retries.

---

## 8. Maintenance Gravity

| Area | Current concern | Maintenance action |
|---|---|---|
| `tests/acceptance.rs` | Broad coverage is concentrated in one large file. | Split by subsystem when changing tests; keep cross-system invariants in a small acceptance layer. |
| `src/core/simulation/` | Simulation includes many workload-specific engines and report paths. | Keep inputs, assumptions, and output schemas explicit; avoid presenting a study as a reusable production component without review. |
| `docs/COMMISSION-*` | Research corpus includes large generated traces and reports. | Preserve source artifacts needed for reproducibility; summarize the claim and caveats in the report index. |
| Root and collection indexes | New documents can be orphaned. | Require `npm run docs:check` before merging documentation changes. |

**Documentation gaps:** Track through the [Code-to-Doc Map](docs/CODE_TO_DOC_MAP.md) and the documentation checker. Do not report a gap-free state without a current passing check.

---

## 9. Centralization and Code-Soup Audit

- Zone ownership is configured in `stability.config.json` and `spider.spec.json`.
- Interfaces remain owned by `src/domain/interfaces/`.
- `src/core/simulation/` is the home for simulation orchestration; domain simulation records stay in `src/domain/`.
- Strict architectural audit: `node bin/joy-check.mjs . --theme strict`.
- Complete code, architecture, documentation, and Trinity gate: `npm run verify`.

---

## 10. Decision Log

### 2026-11-11 — Documentation governance is a CI gate

- **Decision:** Maintain GALXAI-specific documentation rules and a local `docs:check` rather than applying unrelated HEAV3NS-JOY product-document requirements verbatim.
- **Reason:** GALXAI is a Rust inference fabric with its own document taxonomy, runtime checks, and evidence model.
- **Impact:** Required files, tags, links, indexes, ADR/playbook/post-mortem sections, and CI wiring are checked from this repository.
