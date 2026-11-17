<!-- [LAYER: UI] -->
# GALXAI: Selective Inference Reuse and Capacity Studies

<div align="center">

```text
 ██████╗  █████╗ ██╗     ██╗  ██╗ █████╗ ██╗
██╔════╝ ██╔══██╗██║     ╚██╗██╔╝██╔══██╗██║
██║  ███╗███████║██║      ╚███╔╝ ███████║██║
██║   ██║██╔══██║██║      ██╔██╗ ██╔══██║██║
╚██████╔╝██║  ██║███████╗██╔╝ ██╗██║  ██║██║
 ╚═════╝ ╚═╝  ╚═╝╚══════╝╚═╝  ╚═╝╚═╝  ╚═╝╚═╝
```

### High-Performance Federated Inference Fabric • JoyRide™ Reuse • Empirical Capacity Studies

[![Rust](https://img.shields.io/badge/Rust-1.75%2B-orange.svg?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![Joyzoning Sovereign](https://img.shields.io/badge/Architecture-Joyzoning_Sovereign_98%25-blueviolet.svg?style=flat-square)](docs/CONSTITUTION.md)
[![Acceptance Tests](https://img.shields.io/badge/Acceptance_Tests-84%2F84_Passing-brightgreen.svg?style=flat-square)](tests/acceptance.rs)
[![Dependencies](https://img.shields.io/badge/Dependencies-Zero_External_Network-success.svg?style=flat-square)](#what-is-implemented)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![Specification](https://img.shields.io/badge/Spec-Canonical_Model-informational.svg?style=flat-square)](spec/00-CANONICAL-MODEL.md)

<p align="center">
  <b>GALXAI</b> (HEAV3NS Federated Inference Fabric) is a deterministic Rust runtime model and empirical research harness for <b>selective inference reuse</b>, <b>concurrent single-flight consolidation</b>, and <b>cross-population capacity liberation</b> under constrained LLM provider bottlenecks.
</p>

</div>

---

<details>
<summary>🌐 <b>Read this overview in another language (18 Translations Available)</b></summary>

<br/>

| Region | Language | File Link |
|---|---|---|
| **East Asia** | 简体中文 (Simplified Chinese) | <span lang="zh-CN">[README.zh-CN.md](docs/i18n/README.zh-CN.md)</span> |
| | 繁體中文 (Traditional Chinese) | <span lang="zh-TW">[README.zh-TW.md](docs/i18n/README.zh-TW.md)</span> |
| | 日本語 (Japanese) | <span lang="ja-JP">[README.ja-JP.md](docs/i18n/README.ja-JP.md)</span> |
| | 한국어 (Korean) | <span lang="ko-KR">[README.ko-KR.md](docs/i18n/README.ko-KR.md)</span> |
| **Southeast Asia & South Asia** | Tiếng Việt (Vietnamese) | <span lang="vi">[README.vi.md](docs/i18n/README.vi.md)</span> |
| | Bahasa Indonesia (Indonesian) | <span lang="id">[README.id.md](docs/i18n/README.id.md)</span> |
| | हिन्दी (Hindi) | <span lang="hi">[README.hi.md](docs/i18n/README.hi.md)</span> |
| **Americas** | Español (Latinoamérica) | <span lang="es-419">[README.es-419.md](docs/i18n/README.es-419.md)</span> |
| | Português (Brasil) | <span lang="pt-BR">[README.pt-BR.md](docs/i18n/README.pt-BR.md)</span> |
| **Europe** | Français (French) | <span lang="fr">[README.fr.md](docs/i18n/README.fr.md)</span> |
| | Deutsch (German) | <span lang="de">[README.de.md](docs/i18n/README.de.md)</span> |
| | Italiano (Italian) | <span lang="it">[README.it.md](docs/i18n/README.it.md)</span> |
| | Русский (Russian) | <span lang="ru">[README.ru.md](docs/i18n/README.ru.md)</span> |
| | Українська (Ukrainian) | <span lang="uk">[README.uk.md](docs/i18n/README.uk.md)</span> |
| | Polski (Polish) | <span lang="pl">[README.pl.md](docs/i18n/README.pl.md)</span> |
| | Català (Catalan) | <span lang="ca">[README.ca.md](docs/i18n/README.ca.md)</span> |
| **Middle East & West Asia** | Türkçe (Turkish) | <span lang="tr">[README.tr.md](docs/i18n/README.tr.md)</span> |
| | العربية (Arabic) | <span lang="ar" dir="rtl">[README.ar.md](docs/i18n/README.ar.md)</span> |

</details>

---

## ⚡ Quick Navigation

- [🚀 30-Second Quickstart](#-30-second-quickstart) — Build, run, and inspect results with zero API keys.
- [🧠 The Core Problem: Why Inference Reuse?](#-the-core-problem-why-inference-reuse) — The research question and causal mechanisms.
- [🔬 Execution Strategies & Mechanism Matrix](#-execution-strategies--mechanism-matrix) — Direct, JoyRide, Single-Flight, Full, and Selective.
- [📊 Key Empirical Findings & Evidence](#-key-empirical-findings--evidence) — Capacity liberation (Commission 13) and Direct bypass (Commission 7).
- [🏗️ The 5-Zone Sovereign Architecture](#-the-5-zone-sovereign-architecture) — Joyzoning standard, zero-leak layers, and SPI-201 compliance.
- [💻 Interactive Terminal Demonstration](#-interactive-terminal-demonstration) — In-process run, comparison matrix, and study sweeps.
- [🛡️ System Implementation Boundary](#-system-implementation-boundary) — In-process reality vs modeled adapters.
- [🌐 Axum HTTP API & Streaming Delivery](#-axum-http-api--streaming-delivery) — REST endpoints, SSE event streams, and CAS blobs.
- [🧭 Documentation Portal & Deep Dives](#-documentation-portal--deep-dives) — Knowledgebase, ADRs, specifications, and workflows.
- [🤝 Workspace Verification & Standards](#-workspace-verification--standards) — Full audit gates and Trinity primitives.

---

## 🚀 30-Second Quickstart

You need **Rust stable** (1.75+) and **Node.js 20+**. You do **not** need cloud credentials, API keys, or `npm install` to run demonstrations and studies. Everything executes locally and deterministically.

### 1. Build and Run the Local Demonstration

```bash
cargo build
cargo run
```

```text
Submitted Run: run_bbb4e146c76b4dd798b1fdaad72194ee (status=Dispatched, events_url=/v1/runs/run_bbb4e146c76b4dd798b1fdaad72194ee/events)
Runner completed Run: run_bbb4e146c76b4dd798b1fdaad72194ee -> status=Succeeded
Persisted R2 Event Segments (4):
  id=1 event=run.started data={"run_id":"run_bbb4e146c76b4dd798b1fdaad72194ee"}
  id=2 event=response.delta data={"text":"[OpenAI:gpt-4o] Normalized response to: "}
  id=3 event=response.delta data={"text":"Explain distributed execution."}
  id=4 event=run.completed data={"result_url":"/v1/runs/run_bbb4e146c76b4dd798b1fdaad72194ee/result"}
Final Result Output: [OpenAI:gpt-4o] Normalized response to: Explain distributed execution.
R2 Manifest Checksum: ebda5e915b1b9243d85f782795dc8f9aa44e24bfada08692a8f49b7cfa118063 | Total Tokens: 29
```

### 2. Compare Execution Strategies in Real-Time

Run the live comparative strategy evaluation across Direct, JoyRide, Single-Flight, and Full GALX:

```bash
cargo run -- simulate --compare
```

```text
=== COMPARATIVE STRATEGY EVALUATION: Workload I (Mixed Workload) ===
Strategy                 | Total Cost   | Net Savings  | p95 Ticks  | Savings % 
-------------------------+--------------+--------------+------------+-----------
Strategy A (Direct Execution) | 1005042.30   | 0.00         | 152        | 0.0      %
Commission 7: JoyRide Only | 543544.23    | 461498.07    | 72         | 45.9     %
Commission 7: Single-Flight Only | 433144.72    | 571897.58    | 47         | 56.9     %
Commission 7: CAS and Buffering | 1003195.13   | 1847.17      | 152        | 0.2      %
Strategy B (Fixed Full GALX) | 262459.92    | 742582.38    | 47         | 73.9     %
Strategy C (Existing Adaptive Heuristics) | 262480.42    | 742561.88    | 47         | 73.9     %
Optimal Cost Strategy:    Strategy B (Fixed Full GALX)
Optimal Latency Strategy: Commission 7: Single-Flight Only
Highest Net Efficiency:   Strategy B (Fixed Full GALX)
```

### 3. Run Offline Capacity Liberation Studies

```bash
cargo run -- simulate --commission12-study --seed 42 --count 100 --json
cargo run -- simulate --commission13-study --seed 42 --count 100 --json
```

> [!NOTE]
> These study commands execute deterministic synthetic research models, not live external API billing telemetry. All findings are derived from peer-audited research commissions.

---

## 🧠 The Core Problem: Why Inference Reuse?

Modern LLM applications (agent swarms, RAG pipelines, code assistants, automated workflows) generate high volumes of **duplicate and near-duplicate requests**. These requests hit provider concurrency limits, exhaust token rate allowances, and impose severe queue latency on innocent, non-duplicate requests.

GALXAI investigates a fundamental systems question:

> **Can safely reusing completed inference results not only avoid redundant provider spend, but liberate shared bottleneck capacity to complete entirely distinct, uncacheable requests—and under what workloads does caching overhead make Direct execution strictly superior?**

```mermaid
flowchart TD
    subgraph Ingress ["1. Request Ingress & Classification"]
        Req["Incoming Inference Request"] --> Policy{"Selective Policy<br/>Evaluator"}
    end

    subgraph Routing ["2. Dynamic Path Selection"]
        Policy -- "Cold / High-Churn / Side-Effects" --> Direct["Direct Execution<br/>(Provider Pass-Through)"]
        Policy -- "Cache-Eligible" --> SFCheck{"In-Flight<br/>Duplicate?"}
        SFCheck -- "Yes (Concurrent Wave)" --> SF["Single-Flight Leader/Waiter<br/>(Coalesce to 1 Call)"]
        SFCheck -- "No (Miss)" --> JoyCheck{"JoyRide Cache<br/>Hit?"}
        JoyCheck -- "Hit (Fresh & Valid)" --> CacheReturn["Serve Cached Result<br/>(0 Provider Calls)"]
        JoyCheck -- "Miss" --> ProviderAttempt["Dispatch to Provider Shard<br/>(1 Provider Attempt)"]
    end

    subgraph Contention ["3. Shared Provider Bottleneck & Liberation"]
        Direct --> ShardPool[("Constrained Provider Pool<br/>(Shared Slots / Rate Limits)")]
        ProviderAttempt --> ShardPool
        CacheReturn -.->|"Liberated Slot"| FreedCapacity["Freed Provider Slot-Time<br/>Reassigned to Queued Jobs"]
        FreedCapacity ==> ShardPool
    end
```

### The Three Operational Pillars

1. **JoyRide™ Safe Reuse**: Deterministic, hash-addressed completed-result reuse. Enforces strict tenant isolation, freshness windows (`immutable`, `versioned`, `bounded_ttl`), and side-effect rules (tool calls bypass reuse).
2. **Single-Flight Consolidation**: Eliminates concurrent duplicate thundering herds. When identical misses arrive while a provider request is already in flight, waiters join the leader's attempt and share the completed result.
3. **Workload-Aware Selective Bypass**: Recognizes when caching is an anti-pattern. Workloads with high churn, low repetition, large payloads, or side effects bypass the caching layer entirely to avoid cache retention tax and hashing overhead.

---

## 🔬 Execution Strategies & Mechanism Matrix

GALXAI formalizes and benchmarks six distinct execution strategies:

| Strategy | Primary Mechanism | Best Used When | Counter-Indicator / Avoid When | Modeled Overhead |
|---|---|---|---|---|
| **Direct Execution** | Raw provider pass-through (baseline) | Cold-unique queries, high churn, side-effecting tool calls, rapid context drift | Repetitive queries, high concurrency spikes | **Zero cache overhead**; pays full provider cost |
| **JoyRide Only** | Hash-addressed completed-result cache | Sequential identical repeats, static system prompts, stable RAG contexts | High churn, dynamic timestamps, side-effecting tools | Low (SHA-256 fingerprinting + memory/storage retention) |
| **Single-Flight Only** | Concurrent miss coalescing (leader/waiter) | Simultaneous identical spikes, bursty agent loops | Sequential repeats arriving after leader completes | Minimal (concurrency mutex/condvar coordination) |
| **JoyRide + Single-Flight** | Completed reuse + in-flight consolidation | Blended repetitive and bursty identical requests | Purely unique traffic | Low combined coordination overhead |
| **Full GALX** | JoyRide + Single-Flight + CAS + Write Buffering | Large payloads with repetitive sub-blocks | Workloads where storage/buffering overhead exceeds compute savings | Moderate (CAS indexing + dirty write buffer accounting) |
| **Selective GALX** | Workload-aware gate: routes eligible to Pair, rest to Direct | Mixed populations sharing constrained provider bottlenecks | Workloads where classification cost exceeds optimization benefit | **Minimal**: Half the overhead of Full GALX on mixed traffic |

---

## 📊 Key Empirical Findings & Evidence

GALXAI's research commissions (7 through 15) establish empirical benchmarks across controlled synthetic workloads. The findings reveal both dramatic systems benefits and crucial boundaries.

### 🌟 Finding 1: Cross-Population Capacity Liberation (Commission 13)

The central discovery of GALXAI is that **inference reuse creates a cross-population capacity externality**: avoiding duplicate work for repetitive requests frees up provider slot-time for *completely distinct, cold-unique requests* that cannot themselves be cached.

In a matched seed-42 benchmark (`repetitive_vs_cold_unique`, 40 repetitive target requests + 40 cold-unique competing requests sharing a constrained 2-slot provider bottleneck):

| Execution Configuration | Target Completions | Cold Competitor Completions | Total Completions | Provider Attempts | p95 Latency | Provider Utilization | Modeled GALX Overhead |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| **Direct Execution** | 8 / 40 | 7 / 40 | 15 / 80 | 71 | 6,000 ms | 99.63% | **$0.000000** |
| **JoyRide Only** | 40 / 40 | 39 / 40 | 79 / 80 | 68 | 5,111 ms | 93.96% | $0.003080 |
| **Single-Flight Only** | 8 / 40 | 7 / 40 | 15 / 80 | 71 | 6,000 ms | 99.63% | $0.000000 |
| **JoyRide + Single-Flight** | 40 / 40 | 39 / 40 | 79 / 80 | 68 | 5,111 ms | 93.96% | $0.003080 |
| **Selective GALX** | 40 / 40 | 39 / 40 | **79 / 80** | 68 | 5,110 ms | 93.96% | **$0.003080** |
| **Full GALX** | 40 / 40 | 39 / 40 | **79 / 80** | 68 | 5,142 ms | 93.96% | $0.006160 |

#### Quantitative Breakdown

- **+457.1% Cold Competitor Throughput**: Cold competitor completions rose from **7 to 39** (32 additional jobs completed) purely because target work was reused and released provider slot-time.
- **50% Overhead Reduction**: Selective GALX matched Full GALX's 79 completions at **half the modeled GALX charge** ($0.003080 vs $0.006160) because cold competitors bypassed caching machinery.
- **Provider Slot-Time Relief**: Redundant provider slot-time plummeted from **134,269 ms to 17,271 ms**.

> [!IMPORTANT]
> **Service Gate Transparency**: Despite completing 79 of 80 requests, this run **failed its service gates**: p95 latency was 5,110 ms (against a 3,000 ms target), failure/deadline rate was 1.25% (against a 1% ceiling), and provider utilization was 93.96% (against an 85% limit). This is modeled capacity reallocation under heavy saturation, demonstrating why backpressure and admission control are essential. Commission 13 reports **$0 realized savings**.

---

### ⚠️ Finding 2: The Direct Bypass Imperative (Commission 7 & ADR-0007)

Optimizations carry fixed overheads (SHA-256 fingerprinting, lock contention, memory retention, cache indexing). On workloads with low reuse probability, **universal caching is an anti-pattern**.

- **High-Churn Counterexample (Commission 7)**: On a 100-request high-churn workload, Full GALX cost **302,512 modeled units**, while Direct cost **301,196 units**. Direct was **1,316 units (0.4%) cheaper**.
- **Saturation Gate Sweep (Commission 13)**: Across a 175-point parameter sweep, Direct passed **69 all-gate points**, Selective passed **61**, and Full GALX passed only **44**.
- **Conclusion**: Workload-aware Direct bypass is not a fallback; it is a primary architectural requirement. See [ADR-0007: Selective Execution with Direct Bypass](docs/adr/ADR-0007-selective-execution-with-direct-bypass.md).

---

### 🔄 Finding 3: Orthogonality of JoyRide vs Single-Flight (Commission 12)

JoyRide and Single-Flight solve two fundamentally distinct problems:

- **JoyRide** solves *sequential repeats* occurring after an initial request completes.
- **Single-Flight** solves *concurrent duplicate waves* that overlap before any result is cached.

In Commission 12's 100-request concurrent duplicate storm:
- **Direct**: Started 44 provider attempts, p95 latency **3,932 ms**.
- **JoyRide + Single-Flight**: Started only **5 provider attempts**, p95 latency dropped to **490 ms**.

See the full [Commission 15 Final Claim Validation](docs/COMMISSION-15-FINAL-CLAIM-VALIDATION.md) and [Commission 15C Deck Findings Review](docs/COMMISSION-15C-DECK-FINDINGS-REVIEW.md).

---

## 🏗️ The 5-Zone Sovereign Architecture

GALXAI is engineered under the **Joyzoning Sovereign Architecture Standard** (`stability.config.json` and `spider.spec.json`). The codebase is strictly partitioned into five geographic layers to prevent architectural erosion, circular dependencies, and state poisoning:

```text
┌────────────────────────────────────────────────────────────────────────┐
│                        UI / API / CLI LAYER                            │
│  src/ui/ • src/api.rs • src/main.rs • tests/ • bin/                    │
│  HTTP routes, CLI runner, SSE streaming delivery, acceptance suites    │
└────────────────────────────────────┬───────────────────────────────────┘
                                     │ (routes user intent)
┌────────────────────────────────────▼───────────────────────────────────┐
│                             CORE LAYER                                 │
│  src/core/ • src/execution.rs • src/federation.rs • workflows/         │
│  State machine, JoyRide engine, Single-flight, simulation harness      │
└──────────────────┬─────────────────────────────────┬───────────────────┘
                   │                                 │
    (coordinates)  │                                 │ (implements contracts)
                   ▼                                 ▼
┌────────────────────────────────────┐ ┌─────────────────────────────────┐
│           DOMAIN LAYER             │ │      INFRASTRUCTURE LAYER       │
│  src/domain/ • spec/               │ │  src/crypto.rs • src/ledger.rs  │
│  Entities, Value Objects, Specs,   │ │  src/providers.rs • storage.rs  │
│  Formal Interfaces (I*.rs)         │ │  In-process D1/R2/Vault mocks   │
│  [HARD INVARIANT: 0% I/O]          │ │  [BOUND TO DOMAIN INTERFACES]   │
└──────────────────▲─────────────────┘ └─────────────────▲───────────────┘
                   │                                     │
                   └──────────────────┬──────────────────┘
                                      │
┌─────────────────────────────────────┴──────────────────────────────────┐
│                            PLUMBING LAYER                              │
│  src/plumbing/                                                         │
│  Stateless crypto primitives, SharedState<T>, Joyzoning architecture   │
│  [LEAF DEPENDENCY: Imports nothing, completely isolated]               │
└────────────────────────────────────────────────────────────────────────┘
```

### Architectural Invariants Enforced by CI

- **Zero I/O in Domain**: `src/domain/` never imports networking, storage, filesystem, or runtime executors.
- **Contractual Sovereignty**: Infrastructure adapters bind exclusively to formal domain traits (`ID1Ledger`, `IR2ObjectStore`, `ICredentialVault`, `IProviderAdapterRegistry`).
- **No Circular Dependencies (`SPI-201`)**: Runtime cyclic dependencies are strictly prohibited and verified by Tarjan articulation analysis.
- **Layer Header Enforcement**: Every source file begins with an explicit `[LAYER: <ZONE>]` header tag.

---

## 💻 Interactive Terminal Demonstration

### Complete In-Process Inference Demo

Run `cargo run` to execute an end-to-end inference flow through the fabric:

```bash
cargo run
```

```text
Submitted Run: run_bbb4e146c76b4dd798b1fdaad72194ee (status=Dispatched, events_url=/v1/runs/run_bbb4e146c76b4dd798b1fdaad72194ee/events)
Runner completed Run: run_bbb4e146c76b4dd798b1fdaad72194ee -> status=Succeeded
Persisted R2 Event Segments (4):
  id=1 event=run.started data={"run_id":"run_bbb4e146c76b4dd798b1fdaad72194ee"}
  id=2 event=response.delta data={"text":"[OpenAI:gpt-4o] Normalized response to: "}
  id=3 event=response.delta data={"text":"Explain distributed execution."}
  id=4 event=run.completed data={"result_url":"/v1/runs/run_bbb4e146c76b4dd798b1fdaad72194ee/result"}
Final Result Output: [OpenAI:gpt-4o] Normalized response to: Explain distributed execution.
R2 Manifest Checksum: ebda5e915b1b9243d85f782795dc8f9aa44e24bfada08692a8f49b7cfa118063 | Total Tokens: 29
```

### Running the 84-Test Acceptance Suite

Execute the full suite of acceptance criteria verifying multi-tenant isolation, cache invalidation, single-flight failovers, and adversarial recovery:

```bash
cargo test
```

```text
running 84 tests
test test_01_one_provider_one_key_success ... ok
test test_06_duplicate_submission_returns_original_run ... ok
test test_12_strict_tenant_isolation_boundary ... ok
test test_24_single_flight_coalesces_concurrent_identical_requests ... ok
test test_28_side_effecting_tool_calls_bypass_reuse ... ok
test test_38_automatic_pre_execution_token_compression ... ok
test test_49_cross_tenant_security_and_indistinguishable_probing ... ok
test test_87_commission13_conserves_capacity_and_separates_realized_value ... ok
...
test result: ok. 84 passed; 0 failed; 0 ignored; finished in 2.52s
```

---

## 🛡️ System Implementation Boundary

To ensure research reproducibility and zero setup friction, GALXAI distinguishes between **in-process runtime components** and **modeled cloud boundaries**:

| Component | Current Implementation Status | Notes |
|---|---|---|
| **Federated State Machine** | ✅ Full in-process async Rust | Complete run lifecycle (`Dispatched`, `Running`, `Succeeded`, `Failed`, `Reconciling`) |
| **JoyRide™ Cache Engine** | ✅ Full in-process implementation | SHA-256 fingerprinting, TTL sweeps, LRU budget eviction, compression |
| **Single-Flight Coordinator** | ✅ Full in-process implementation | Mutex/Condvar leader-waiter synchronization, panic-resilient failover |
| **HTTP API & Event Streaming** | ✅ Live Axum router (`src/api.rs`) | REST routes, SSE event streaming, CAS blob endpoints |
| **Provider Shards & Keys** | 🔬 Deterministic local mock | Generates realistic token streams and injects faults; **no live HTTP provider calls** |
| **Cloudflare D1 / R2 / DOs** | 🔬 In-memory interface adapters | Adheres strictly to `ID1Ledger` and `IR2ObjectStore` traits; no live cloud deployment |
| **Economic & Cost Studies** | 🔬 Synthetic research models | Models slot-time, memory retention, and synthetic costs; **not production invoices** |

See [System Architecture Reference](docs/knowledgebase/01-system-architecture.md) for detailed adapter specifications.

---

## 🌐 Axum HTTP API & Streaming Delivery

GALXAI exposes a complete HTTP API router in `src/api.rs`:

| Method | Endpoint | Description |
|---|---|---|
| `POST` | `/v1/auth/signup`, `/v1/auth/login` | Self-service account/tenant creation and session authentication |
| `GET`/`POST` | `/v1/auth/tokens`, `/v1/auth/audit` | Scoped 6-role RBAC API token issuance/revocation and audit log |
| `POST` | `/v1/runs` | Submit a run request with tenant auth and workload selection |
| `GET` | `/v1/runs/:id` | Poll execution status and metadata |
| `GET` | `/v1/runs/:id/events` | Stream live Server-Sent Events (SSE) or replay stored segments |
| `GET` | `/v1/runs/:id/result` | Retrieve terminal execution result and token accounting |
| `GET` | `/v1/runs/:id/manifest` | Retrieve R2 object store manifest with cryptographic checksum |
| `GET` | `/v1/cache/stats` | Inspect JoyRide cache hits, misses, evictions, and byte retention |
| `POST` | `/v1/cache/invalidate` | Invalidate cache entries by tenant, tag, or prefix |
| `POST` | `/v1/compress` | Lossless token compression service for prompts |
| `POST` | `/v1/cas` | Content-Addressable Storage (CAS) blob deduplication |

---

## 🧭 Documentation Portal & Deep Dives

The repository contains an exhaustive, peer-reviewed documentation suite:

```text
docs/
├── GETTING_STARTED.md               # First-time builder walkthrough
├── PROJECT_MAP.md                   # Complete source-tree zone map
├── CONSTITUTION.md                  # Five Invariants of Joyzoning
├── CODEBASE_STANDARDS.md            # Coding standards and style guide
├── CODE_TO_DOC_MAP.md               # Code-to-documentation traceability index
│
├── knowledgebase/                   # Stable engineering references
│   ├── 01-system-architecture.md    # Fabric topology and adapter boundaries
│   ├── 02-domain-model.md           # Entity aggregates and run state machine
│   ├── 03-security-isolation.md     # AES-256-GCM vault and tenant boundaries
│   ├── 04-api-reference.md          # HTTP delivery and SSE protocol
│   ├── 05-joyride-cache.md          # JoyRide hashing, LRU, and invalidation
│   └── 06-execution-strategies.md   # Strategy candidate evaluation
│
├── adr/                             # Architectural Decision Records
│   ├── ADR-0001-joy-zoning.md       # Geographic layer boundaries
│   ├── ADR-0005-single-flight.md    # Concurrent duplicate coalescing
│   └── ADR-0007-selective-bypass.md # Why Direct bypass remains mandatory
│
└── research/                        # Commission research reports
    ├── COMMISSION-15-VALIDATION.md  # Final claim validation and audit
    ├── COMMISSION-15C-REVIEW.md     # Deck findings review and slide audit
    └── COMMISSION-13-RESULTS.json   # Machine-readable capacity study data
```

Explore the complete [Documentation Guide](docs/DOCS_GUIDE.md) and [Documentation Portal](docs/README.md).

---

## 🤝 Workspace Verification & Standards

Before opening a pull request, verify that your changes adhere to strict Joyzoning compliance:

```bash
# 1. Full CI-equivalent verification gate
npm run verify

# 2. Rust formatting and unit/acceptance test suites
cargo fmt --all -- --check
cargo test

# 3. Strict Joyzoning architectural audit (100% compliance required)
node bin/joy-check.mjs . --theme strict

# 4. Documentation structure, relative link, and header validation
npm run docs:check

# 5. Full-stack local API and 10-stage Chromium E2E user journey evaluation
npm run verify:frontend && npm run test:local && npm run test:journey
```

### The Portable Trinity Tools (`bin/joy-trinity.mjs`)

GALXAI bundles three zero-dependency operational primitives in `bin/joy-trinity.mjs`:

```bash
# Run Trinity diagnostic self-test (BroccoliQueue, BufferedDb, AgentSwarm)
node bin/joy-trinity.mjs selftest

# Inspect environment and operational state directory
node bin/joy-trinity.mjs doctor

# Classify incoming tasks using the autonomous specialist swarm
node bin/joy-trinity.mjs swarm classify --task "Optimize provider allocation"
```

---

## 📜 License

Licensed under the **MIT License**. See [LICENSE](LICENSE) for details.

Copyright © 2026 HEAV3NS.
