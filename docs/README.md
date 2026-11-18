<!-- [LAYER: UI] -->
# GALXAI Documentation Portal

This portal is the authoritative entry point for architecture, APIs, operations, engineering methods, and research records in the HEAV3NS Federated Inference Fabric.

## At a glance

| Need | Start here |
|---|---|
| Learn the repository and make a first change | [Getting Started](GETTING_STARTED.md) |
| Read a localized project overview | [README translations](i18n/README.md) |
| Understand zones, paths, and interfaces | [Constitution](CONSTITUTION.md) · [Project Map](PROJECT_MAP.md) · [Codebase Standards](CODEBASE_STANDARDS.md) |
| Find which docs a code change affects | [Code-to-Doc Map](CODE_TO_DOC_MAP.md) |
| Understand system behavior | [Knowledgebase](knowledgebase/README.md) |
| Configure CMS Link-in-Bio, QR/NFC, Analytics, Live Chat & Enterprise Commerce | [KB-07: Bio, QR, NFC & Analytics](knowledgebase/07-cms-link-in-bio-qr-nfc-and-analytics.md) · [KB-08: Live Messenger Chat & Inbox](knowledgebase/08-cms-live-messenger-chat-and-owner-inbox.md) · [KB-09: Enterprise Admin, RBAC & Unified Commerce](knowledgebase/09-cms-admin-panel-rbac-auth-and-enterprise-ops.md) |
| Review self-service Auth/RBAC & run 10-stage E2E evaluation | [KB-10: End-to-End User Journey & Auth](knowledgebase/10-end-to-end-user-journey-evaluation.md) · [Workflow 06: Journey Plan](../workflows/06-END-TO-END-JOURNEY-TEST-AND-EVALUATION-PLAN.md) |
| Understand Tenant, Application & Installation Isolation | [KB-11: Three-Boundary Isolation](knowledgebase/11-tenant-application-isolation-and-fault-domains.md) · [ADR-0009](adr/ADR-0009-three-boundary-tenant-application-isolation.md) · [PB-006](playbooks/PB-006-tenant-application-quarantine-and-recovery.md) · [Commission 19 Isolation Report](COMMISSION-19-ISOLATION-REPORT.md) |
| Style & theme microsites cleanly without mutating content | [KB-12: Microsite Theme & Template System](knowledgebase/12-microsite-theme-and-template-system.md) · [ADR-0010](adr/ADR-0010-hybrid-json-theme-and-template-architecture.md) · [Spec 06: Theme & Template Spec](../spec/06-MICROSITE-THEME-AND-TEMPLATE-SPEC.md) · [Commission 20 Theme System Report](COMMISSION-20-THEME-SYSTEM-REPORT.md) |
| Compare Direct, JoyRide, single-flight, Full, and selective policies | [Execution strategy reference](knowledgebase/06-execution-strategies-and-candidate-study.md) · [Wiki explanation](wiki/Workload-Aware-Execution-Strategy.md) · [ADR-0007](adr/ADR-0007-selective-execution-with-direct-bypass.md) |
| Recover an operational failure | [Operations](OPERATIONS.md) · [Playbooks](playbooks/README.md) |
| Deploy on Cloudflare-native services | [Cloudflare-Native Architecture](CLOUDFLARE_NATIVE_ARCHITECTURE.md) |
| Review a major decision or incident | [ADRs](adr/README.md) · [Post-mortems](post-mortems/README.md) |
| Review modeled findings | [Commission reports](README.md#research-and-commission-records) and the `docs/COMMISSION-*` reports |

## Project configuration

The architecture boundary is defined in `stability.config.json` and `spider.spec.json`. The [Constitution](CONSTITUTION.md) explains the invariants; [AGENTS.md](../AGENTS.md) gives coding agents the required workflow; [SOUL.md](../SOUL.md) states operating principles.

## Reading paths by audience

### New contributors

[Getting Started](GETTING_STARTED.md) → [System Architecture](knowledgebase/01-system-architecture.md) → [Codebase Standards](CODEBASE_STANDARDS.md) → [Contributing](../CONTRIBUTING.md).

### API and integration engineers

[API reference](knowledgebase/04-api-reference-and-delivery-modes.md) → [Domain model](knowledgebase/02-domain-model-and-state-machine.md) → [Security](knowledgebase/03-security-and-tenant-isolation.md) → relevant [playbook](playbooks/README.md).

### Operators and incident responders

[Operations](OPERATIONS.md) → [Playbooks](playbooks/README.md) → related [post-mortem](post-mortems/README.md) and [ADR](adr/README.md).

### Architecture and research reviewers

[Constitution](CONSTITUTION.md) → [ADRs](adr/README.md) → [Commission reports](#research-and-commission-records) → [final claim validation](COMMISSION-15-FINAL-CLAIM-VALIDATION.md).

## Where to document what

| Content | Location |
|---|---|
| Binding architecture rules | `spec/` and [Constitution](CONSTITUTION.md) |
| Engineering procedures | `workflows/` |
| Stable implementation reference | [Knowledgebase](knowledgebase/README.md) |
| Conceptual explanations and FAQ | [Wiki](wiki/README.md) |
| Durable architecture choices | [ADRs](adr/README.md) |
| Incident analysis and corrective actions | [Post-mortems](post-mortems/README.md) |
| Operator recovery procedures | [Playbooks](playbooks/README.md) |
| Reproducible benchmark or simulation evidence | Research and commission records below |

See the [Documentation Guide](DOCS_GUIDE.md) for layer tags, linking, templates, evidence, and review rules.

## Documentation map

```mermaid
flowchart TD
  R[README and Getting Started] --> K[Knowledgebase: reference]
  R --> W[Wiki: explanation]
  S[spec and Constitution] --> A[ADRs: decisions]
  P[workflows] --> O[Playbooks: operations]
  O --> M[Post-mortems: learning]
  C[Commission records] --> F[Claim validation]
```

### Governance and maintenance

- [Documentation Guide](DOCS_GUIDE.md)
- [Code-to-Doc Map](CODE_TO_DOC_MAP.md)
- [Codebase Standards](CODEBASE_STANDARDS.md)
- [Maintainer Guide](MAINTAINER.md)
- [CI Integration](CI_INTEGRATION.md)
- [Release process](RELEASING.md)
- [Security Best Practices](SECURITY_BEST_PRACTICES.md)
- [Glossary](GLOSSARY.md)

### Technical knowledge

- [Knowledgebase index](knowledgebase/README.md)
- [Engineering Wiki index](wiki/README.md)
- [ADRs](adr/README.md)
- [Playbooks](playbooks/README.md)
- [Post-mortems](post-mortems/README.md)
- [Project Map](PROJECT_MAP.md)

## Research and commission records

Commission reports preserve their stated method, configuration, source artifacts, result, and limitations. Values may be synthetic, estimated, or assumed; they are not production measurements unless a report says otherwise. Each direct commission document is indexed below.

### Commission 3

- [Commission 3 INTELLIGENT INFRASTRUCTURE EFFICIENCY](COMMISSION-3-INTELLIGENT-INFRASTRUCTURE-EFFICIENCY.md)

### Commission 4

- [Commission 4 SYSTEMS HARDENING AND OPERATIONAL EXCELLENCE](COMMISSION-4-SYSTEMS-HARDENING-AND-OPERATIONAL-EXCELLENCE.md)

### Commission 5

- [Commission 5 THE ZENITH REPORT](COMMISSION-5-THE-ZENITH-REPORT.md)

### Commission 6

- [Commission 6 THE ZENITH REPORT](COMMISSION-6-THE-ZENITH-REPORT.md)

### Commission 7

- [Commission 7 ARCHITECTURE REPORT](COMMISSION-7-ARCHITECTURE-REPORT.md)
- [Commission 7 OPERATOR RUNBOOK](COMMISSION-7-OPERATOR-RUNBOOK.md)
- [Commission 7 RESEARCH FINDINGS](COMMISSION-7-RESEARCH-FINDINGS.md)
- [Commission 7 THE ZENITH REPORT](COMMISSION-7-THE-ZENITH-REPORT.md)
- [Commission 7 VERIFICATION APPENDIX](COMMISSION-7-VERIFICATION-APPENDIX.md)

### Commission 8

- [Commission 8 ARCHITECTURE REPORT](COMMISSION-8-ARCHITECTURE-REPORT.md)
- [Commission 8 OPERATOR RUNBOOK](COMMISSION-8-OPERATOR-RUNBOOK.md)
- [Commission 8 RESEARCH FINDINGS](COMMISSION-8-RESEARCH-FINDINGS.md)

### Commission 9

- [Commission 9 ARCHITECTURE REPORT](COMMISSION-9-ARCHITECTURE-REPORT.md)
- [Commission 9 OPERATOR RUNBOOK](COMMISSION-9-OPERATOR-RUNBOOK.md)
- [Commission 9 RESEARCH FINDINGS](COMMISSION-9-RESEARCH-FINDINGS.md)

### Commission 10

- [Commission 10 ARCHITECTURE REPORT](COMMISSION-10-ARCHITECTURE-REPORT.md)
- [Commission 10 OPERATOR RUNBOOK](COMMISSION-10-OPERATOR-RUNBOOK.md)
- [Commission 10 RESEARCH FINDINGS](COMMISSION-10-RESEARCH-FINDINGS.md)

### Commission 11

- [Commission 11 ARCHITECTURE REPORT](COMMISSION-11-ARCHITECTURE-REPORT.md)
- [Commission 11 CAUSAL EXECUTION TRACE](COMMISSION-11-CAUSAL-EXECUTION-TRACE.md)
- [Commission 11 ECONOMIC ATTRIBUTION](COMMISSION-11-ECONOMIC-ATTRIBUTION.md)
- [Commission 11 OPERATOR RUNBOOK](COMMISSION-11-OPERATOR-RUNBOOK.md)
- [Commission 11 PRODUCTION SYNTHETIC INFRASTRUCTURE](COMMISSION-11-PRODUCTION-SYNTHETIC-INFRASTRUCTURE.md)
- [Commission 11 PRODUCTION VIABILITY ASSESSMENT](COMMISSION-11-PRODUCTION-VIABILITY-ASSESSMENT.md)
- [Commission 11 RESEARCH FINDINGS](COMMISSION-11-RESEARCH-FINDINGS.md)
- [Commission 11 THE ZENITH REPORT](COMMISSION-11-THE-ZENITH-REPORT.md)
- [Commission 11 WORKLOAD DISTRIBUTION](COMMISSION-11-WORKLOAD-DISTRIBUTION.md)

### Commission 12

- [Commission 12 ARCHITECTURE REPORT](COMMISSION-12-ARCHITECTURE-REPORT.md)
- [Commission 12 CACHE SINGLE FLIGHT CORRECTNESS](COMMISSION-12-CACHE-SINGLE-FLIGHT-CORRECTNESS.md)
- [Commission 12 CONTROLLED DEPLOYMENT ASSESSMENT](COMMISSION-12-CONTROLLED-DEPLOYMENT-ASSESSMENT.md)
- [Commission 12 DURABILITY CONCURRENCY VALIDATION](COMMISSION-12-DURABILITY-CONCURRENCY-VALIDATION.md)
- [Commission 12 ECONOMIC CALIBRATION](COMMISSION-12-ECONOMIC-CALIBRATION.md)
- [Commission 12 OPERATOR RUNBOOK](COMMISSION-12-OPERATOR-RUNBOOK.md)
- [Commission 12 PRODUCTION READINESS](COMMISSION-12-PRODUCTION-READINESS.md)
- [Commission 12 PROVIDER EXECUTION VALIDATION](COMMISSION-12-PROVIDER-EXECUTION-VALIDATION.md)
- [Commission 12 REPRESENTATIVE WORKLOAD REPLAY](COMMISSION-12-REPRESENTATIVE-WORKLOAD-REPLAY.md)
- [Commission 12 RESEARCH FINDINGS](COMMISSION-12-RESEARCH-FINDINGS.md)
- [Commission 12 THE ZENITH REPORT](COMMISSION-12-THE-ZENITH-REPORT.md)

### Commission 13

- [Commission 13 ARCHITECTURE REPORT](COMMISSION-13-ARCHITECTURE-REPORT.md)
- [Commission 13 BACKGROUND WORKLOAD COMPETITION](COMMISSION-13-BACKGROUND-WORKLOAD-COMPETITION.md)
- [Commission 13 CAPACITY LIBERATION MODEL](COMMISSION-13-CAPACITY-LIBERATION-MODEL.md)
- [Commission 13 CONSTANT DEMAND RESULTS](COMMISSION-13-CONSTANT-DEMAND-RESULTS.md)
- [Commission 13 ECONOMIC ATTRIBUTION](COMMISSION-13-ECONOMIC-ATTRIBUTION.md)
- [Commission 13 INFRASTRUCTURE SCALING ECONOMICS](COMMISSION-13-INFRASTRUCTURE-SCALING-ECONOMICS.md)
- [Commission 13 OPERATOR RUNBOOK](COMMISSION-13-OPERATOR-RUNBOOK.md)
- [Commission 13 PRODUCTION READINESS](COMMISSION-13-PRODUCTION-READINESS.md)
- [Commission 13 PROVIDER SCHEDULER](COMMISSION-13-PROVIDER-SCHEDULER.md)
- [Commission 13 REPRESENTATIVE WORKLOAD VALIDATION](COMMISSION-13-REPRESENTATIVE-WORKLOAD-VALIDATION.md)
- [Commission 13 RESEARCH FINDINGS](COMMISSION-13-RESEARCH-FINDINGS.md)
- [Commission 13 SATURATION AND THROUGHPUT](COMMISSION-13-SATURATION-AND-THROUGHPUT.md)
- [Commission 13 THE ZENITH REPORT](COMMISSION-13-THE-ZENITH-REPORT.md)

### Commission 14

- [Commission 14 LEDGER DISCREPANCY](COMMISSION-14-LEDGER-DISCREPANCY.md)
- [Commission 14 RESEARCH SYNTHESIS](COMMISSION-14-RESEARCH-SYNTHESIS.md)

### Commission 15

- [Commission 15 FINAL CLAIM VALIDATION](COMMISSION-15-FINAL-CLAIM-VALIDATION.md)
- [Commission 15C DECK FINDINGS REVIEW](COMMISSION-15C-DECK-FINDINGS-REVIEW.md)

### Commission 19

- [Commission 19 TENANT, APPLICATION & TENANT-APPLICATION ISOLATION REPORT](COMMISSION-19-ISOLATION-REPORT.md)

### Commission 20

- [Commission 20 MICROSITE THEME & TEMPLATE SYSTEM REPORT](COMMISSION-20-THEME-SYSTEM-REPORT.md)

### Zenith & E2E Engineering Reports

- [Zenith Commission Cycle 4 Engineering & Verification Report](ZENITH-CYCLE4-ENGINEERING-REPORT.md)
- [Zenith UX Commission Report (Order, Checkout, Cart, Tracking & Admin Flows)](ZENITH-UX-COMMISSION-REPORT.md)
- [End-to-End User Journey Test & Evaluation Report](E2E-JOURNEY-EVALUATION-REPORT.md)

Start with [Commission 14 synthesis](COMMISSION-14-RESEARCH-SYNTHESIS.md), [Commission 15 final claim validation](COMMISSION-15-FINAL-CLAIM-VALIDATION.md), [Commission 15C deck review](COMMISSION-15C-DECK-FINDINGS-REVIEW.md), and the [selective-capacity report](../deliverables/THE-ZENITH-Selective-Capacity-Report.pptx). For current code behavior, pair those results with [KB-06](knowledgebase/06-execution-strategies-and-candidate-study.md); local `.commission15-build/` files are build outputs, not canonical research inputs.

## Release & policy

- [Contributing](../CONTRIBUTING.md)
- [Code of Conduct](../CODE_OF_CONDUCT.md)
- [Security Policy](../SECURITY.md)
- [Support](../SUPPORT.md)
- [Changelog](../CHANGELOG.md)
- [Roadmap](../ROADMAP.md)

## Local development

```bash
cargo build
npm run verify
```

`npm run verify` runs formatting, tests, Clippy, the strict Joyzoning audit, documentation checks, and the portable Trinity self-test. See [Getting Started](GETTING_STARTED.md) for focused commands.

## Principles

1. Keep domain rules pure and adapter contracts owned by the domain.
2. Treat ambiguous provider outcomes as unknown until reconciled; never retry blindly.
3. Keep tenant identity attached to credentials, runs, events, and durable artifacts.
4. Keep documentation traceable to code, tests, configurations, and source evidence.
5. Separate measured facts, simulation results, estimates, and assumptions.
