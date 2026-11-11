<!-- [LAYER: UI] -->
# Maintainer Guide

This guide keeps implementation, architecture maps, operational instructions, and public claims synchronized.

## Before review

Check the diff for scope, zone ownership, security exposure, test coverage, and documentation impact. Use the [Code-to-Doc Map](CODE_TO_DOC_MAP.md) to locate required updates. Confirm that generated scratch output, credentials, local absolute paths, and machine-specific links are absent.

## Verification commands

Run the standard local gate:

```bash
npm run verify
```

The gate runs formatting, Rust tests, Clippy, the strict Joyzoning audit, the GALXAI documentation checker, and the Trinity self-test. Focused commands are listed in [Getting Started](GETTING_STARTED.md).

## Review checklist

- [ ] Behavior and failure paths are covered by tests.
- [ ] Domain interfaces remain the only core-to-infrastructure contract.
- [ ] `stability.config.json` and `spider.spec.json` agree with physical paths.
- [ ] All changed Markdown has its correct layer tag and relative links.
- [ ] Required directory indexes and the project/code-to-doc maps are current.
- [ ] ADRs capture lasting architecture changes; playbooks capture operational recovery.
- [ ] Claims distinguish synthetic results from production measurements.
- [ ] Changelog reflects user-visible behavior, CLI, or validation changes.
- [ ] `npm run verify` is green or every failure is reported with evidence.

## Documentation ownership

| Area | Owner document |
|---|---|
| Architecture and module locations | [PROJECT_MAP.md](PROJECT_MAP.md) |
| Source-to-doc update routes | [CODE_TO_DOC_MAP.md](CODE_TO_DOC_MAP.md) |
| Document types and editorial rules | [DOCS_GUIDE.md](DOCS_GUIDE.md) |
| Normative architecture | [CONSTITUTION.md](CONSTITUTION.md) and `spec/` |
| Public HTTP behavior | [API reference](knowledgebase/04-api-reference-and-delivery-modes.md) |
| Operations and recovery | [OPERATIONS.md](OPERATIONS.md) and `playbooks/` |
| Security process | [SECURITY.md](../SECURITY.md) and [Security Best Practices](SECURITY_BEST_PRACTICES.md) |
| Simulation findings | Commission reports and [claim validation](COMMISSION-15-FINAL-CLAIM-VALIDATION.md) |

## Releases and incidents

Follow [RELEASING.md](RELEASING.md) for versioning and release evidence. Record significant incidents using the [post-mortem template](post-mortems/0000-postmortem-template.md), then update the relevant recovery playbook and regression tests.
