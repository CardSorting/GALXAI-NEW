<!-- [LAYER: UI] -->
# Documentation Guide

This guide defines the documentation system for GALXAI. It follows the Diátaxis distinction between tutorials, how-to procedures, reference, and explanation, while preserving engineering decisions and operational learning as separate records.

## Principles

1. **Documentation follows implementation.** Claims about behavior link to the owning code, test, or reproducible result.
2. **Use the right document type.** Normative rules, procedures, reference, rationale, incidents, and research findings have distinct homes.
3. **Use relative links.** Internal Markdown links must resolve within the repository and must not depend on a developer’s local path.
4. **Keep evidence and interpretation separate.** Label simulations, estimates, assumptions, observed results, and unresolved discrepancies explicitly.
5. **Make indexes complete.** Every document in a maintained collection is linked from its directory index and the relevant portal page.
6. **Treat documentation as a change surface.** Update affected pages, indexes, maps, and the changelog with behavior or architecture changes.

## Where content belongs

| Need | Location | Content |
|------|----------|---------|
| Learn the system or make a first change | [Getting Started](GETTING_STARTED.md), [engineering wiki](wiki/README.md) | Tutorials and conceptual explanations |
| State a binding architectural rule | `spec/`, [Constitution](CONSTITUTION.md) | Normative invariants and constraints |
| Explain a repeatable engineering process | `workflows/`, [playbooks](playbooks/README.md) | Implementation methods and operational steps |
| Record a durable design choice | [ADRs](adr/README.md) | Context, options, decision, trade-offs, verification |
| Describe an incident or fault-injection lesson | [Post-mortems](post-mortems/README.md) | Impact, timeline, cause, corrective actions, verification |
| Define stable implementation behavior | [Knowledgebase](knowledgebase/README.md) | Architecture, domain, security, API, and runtime reference |
| Report benchmark or simulation outcomes | `docs/COMMISSION-*` and root commission briefs | Method, configuration, raw artifacts, claims, limitations |
| Explain repository navigation and ownership | [Project Map](PROJECT_MAP.md), [Code-to-Doc Map](CODE_TO_DOC_MAP.md) | Paths, zones, and documentation ownership |

## Required style

- Start every Markdown file with `<!-- [LAYER: UI] -->`, except `spec/**` (`DOMAIN`) and `workflows/**` (`CORE`).
- Start tagged shell, YAML, and TOML files with `# [LAYER: ZONE]`; place a shell tag immediately after its shebang. Keep their path-to-zone map synchronized with `stability.config.json` and `spider.spec.json`.
- Use one H1 title, sentence-case section headings, short paragraphs, and tables for structured comparisons.
- Use fenced code blocks with a language identifier. Show commands from the repository root unless a different directory is required.
- Use descriptive links with repository-relative targets. Never commit `file:///Users/...` links.
- Include source and verification links for quantitative, security, and recovery claims. Preserve units and distinguish modeled values from measured production data.
- Use UTC timestamps for incident and benchmark records; record seed, profile, workload, command, and source artifact when applicable.
- Do not silently replace conflicting measurements. Record both values, identify the source of each, and state which value a summary uses.

## Templates and required sections

- ADRs use [`adr/0000-adr-template.md`](adr/0000-adr-template.md). Every ADR records status, context, decision, consequences, and verification.
- Post-mortems use [`post-mortems/0000-postmortem-template.md`](post-mortems/0000-postmortem-template.md). They include summary, root cause, action items, lessons learned, and verification.
- Operational playbooks include triage signals, a safety invariant, ordered remediation steps, and a verification/rollback check.
- Research reports identify the question, method, inputs, result, limitations, and source artifacts.

## Change workflow

1. Find the owning page in [Code-to-Doc Map](CODE_TO_DOC_MAP.md).
2. Edit the content and every affected directory index.
3. Check that the top layer tag matches the Markdown path and that links are relative.
4. Run `npm run docs:check`.
5. Run the repository verification workflow when code, behavior, or validation configuration changes.

See [Maintainer Guide](MAINTAINER.md) for review and release checks.
