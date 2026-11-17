<!-- [LAYER: UI] -->
# Code-to-Documentation Map

Use this map when changing implementation, configuration, behavior, or operational procedures. Update the linked reference pages and indexes in the same change.

| Change surface | Primary documentation to review |
|---|---|
| `src/domain/**` aggregates, value objects, specifications, events | [Domain model](knowledgebase/02-domain-model-and-state-machine.md), [Constitution](CONSTITUTION.md), [domain ADRs](adr/README.md), [Project Map](PROJECT_MAP.md) |
| `src/domain/cms/**`, `src/plumbing/qr.rs`, `src/infrastructure/cms_analytics.rs`, `src/ui/cms_bio_renderer.rs`, `src/ui/cms_api.rs` | [CMS Link-in-Bio, QR, NFC & Analytics](knowledgebase/07-cms-link-in-bio-qr-nfc-and-analytics.md), [API reference](knowledgebase/04-api-reference-and-delivery-modes.md), [Project Map](PROJECT_MAP.md) |
| `src/domain/cms/chat*`, `src/infrastructure/cms_chat.rs`, `src/ui/cms_chat_api.rs`, `src/ui/cms_messenger_renderer.rs`, `frontend/src/components/workspace/CmsChat*.tsx` | [CMS Live Messenger Chat & Owner Inbox](knowledgebase/08-cms-live-messenger-chat-and-owner-inbox.md), [ADR-0008](adr/ADR-0008-cms-live-messenger-chat-and-tenant-isolation.md), [API reference](knowledgebase/04-api-reference-and-delivery-modes.md), [Project Map](PROJECT_MAP.md) |
| `src/domain/cms/ops*`, `src/domain/cms/product*`, `src/infrastructure/cms_ops*.rs`, `src/infrastructure/press_bridge*.rs`, `src/infrastructure/r2_coherence.rs`, `src/ui/cms_ops_api.rs`, `src/ui/cms_ops_c17_api.rs`, `src/ui/cms_ops_c18_api.rs`, `src/ui/cms_host.rs`, `src/ui/cms_portal_cart.rs`, `src/ui/cms_portal_renderer.rs`, `src/ui/cms_renderer*.rs`, `frontend/src/components/ui/FormControls.tsx`, `frontend/src/components/workspace/WorkspaceSubHeader.tsx`, `frontend/src/components/workspace/ProductIntegrityDrawer.tsx`, `frontend/src/components/workspace/CmsAdmin*.tsx` | [CMS Enterprise Admin Panel, Auth & RBAC](knowledgebase/09-cms-admin-panel-rbac-auth-and-enterprise-ops.md), [API reference](knowledgebase/04-api-reference-and-delivery-modes.md), [Project Map](PROJECT_MAP.md) |
| `src/domain/interfaces/**` contracts | [Domain model](knowledgebase/02-domain-model-and-state-machine.md), [System architecture](knowledgebase/01-system-architecture.md), [Codebase Standards](CODEBASE_STANDARDS.md) |
| `src/core/**` orchestration, routing, JoyRide, simulation | [System architecture](knowledgebase/01-system-architecture.md), [JoyRide reference](knowledgebase/05-joyride-cache-and-joy-zoning.md), [execution strategy reference](knowledgebase/06-execution-strategies-and-candidate-study.md), [research findings](README.md), relevant commission report |
| `src/core/simulation/**` study logic or metrics | [Execution strategy reference](knowledgebase/06-execution-strategies-and-candidate-study.md), relevant `docs/COMMISSION-*` method/results, [Project Map](PROJECT_MAP.md), [research reporting rules](DOCS_GUIDE.md) |
| `src/execution.rs`, `src/federation.rs` | [System architecture](knowledgebase/01-system-architecture.md), [run state machine](knowledgebase/02-domain-model-and-state-machine.md), related ADRs, [operations](OPERATIONS.md), affected playbooks |
| `src/crypto.rs`, `src/plumbing/crypto.rs`, `src/domain/identity.rs` | [Security reference](knowledgebase/03-security-and-tenant-isolation.md), [Security Best Practices](SECURITY_BEST_PRACTICES.md), ADR-0003, SECURITY.md |
| `src/ledger.rs`, `src/infrastructure/ledger_*.rs`, outbox or claims | [API and delivery reference](knowledgebase/04-api-reference-and-delivery-modes.md), ADR-0002, ADR-0005, PM-002, PB-004 |
| `src/storage.rs`, manifests, event segments | [API and delivery reference](knowledgebase/04-api-reference-and-delivery-modes.md), ADR-0004, security reference |
| `src/providers.rs`, `src/infrastructure/endpoint_safety.rs`, or provider error handling | [API reference](knowledgebase/04-api-reference-and-delivery-modes.md), provider playbooks, [Security Best Practices](SECURITY_BEST_PRACTICES.md) |
| `src/infrastructure/**`, `cloudflare/**`, `docker/**` | [Cloudflare-Native Architecture](CLOUDFLARE_NATIVE_ARCHITECTURE.md), [API reference](knowledgebase/04-api-reference-and-delivery-modes.md) |
| `src/api.rs`, `src/main.rs`, `src/ui/**` | [API reference](knowledgebase/04-api-reference-and-delivery-modes.md), [Getting Started](GETTING_STARTED.md), README examples |
| `src/plumbing/**`, `vendor/heav3ns-joy/**`, Joyzoning rules, headers | [Constitution](CONSTITUTION.md), [Codebase Standards](CODEBASE_STANDARDS.md), ADR-0006, [joy-check playbook](playbooks/PB-005-joy-zoning-audit-and-joyride-cache-operations.md) |
| `tests/**`, `frontend/tests/**`, or acceptance criteria | [Maintainer Guide](MAINTAINER.md), affected behavior page, corresponding post-mortem or playbook |
| `bin/**`, CLI commands, package scripts | README, [Getting Started](GETTING_STARTED.md), [Maintainer Guide](MAINTAINER.md), [CI Integration](CI_INTEGRATION.md) |
| `stability.config.json`, `spider.spec.json` | [Project Map](PROJECT_MAP.md), [Codebase Standards](CODEBASE_STANDARDS.md), ADR-0006 |
| `spec/**`, `workflows/**` | [Documentation Guide](DOCS_GUIDE.md), [Constitution](CONSTITUTION.md), affected implementation and index |
| Public behavior, dependency, or workflow | [CHANGELOG](../CHANGELOG.md), [CONTRIBUTING](../CONTRIBUTING.md), relevant reference page |

Update the map when adding or moving a module or when a documentation owner changes.
