<!-- [LAYER: UI] -->
# Security Policy

GALXAI handles tenant-owned provider credentials and durable execution records. Treat suspected credential exposure, cross-tenant access, unsafe retry behavior, and integrity failures as security issues.

## Reporting a vulnerability

Do not disclose an unpatched vulnerability in a public issue. Use GitHub’s private vulnerability reporting for this repository. Include the affected commit or version, impact, reproduction steps, and any suggested mitigation. Do not include live credentials or customer data; use redacted examples.

If private reporting is unavailable, contact a repository maintainer through GitHub and request a private channel. The project makes no response-time guarantee; reporters should avoid further testing against systems they do not own.

## Scope and handling

Reports involving credential storage, tenant isolation, provider request authorization, execution claims, retry/reconciliation, event/result integrity, or dependency vulnerabilities are in scope. The maintainers will assess impact, reproduce in a controlled environment, coordinate a fix, and publish an advisory when appropriate.

See [Security Best Practices](docs/SECURITY_BEST_PRACTICES.md) for implementation requirements and [SECURITY knowledgebase](docs/knowledgebase/03-security-and-tenant-isolation.md) for the current security model.
