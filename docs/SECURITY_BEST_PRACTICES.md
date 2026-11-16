<!-- [LAYER: UI] -->
# Security Best Practices

These practices describe the intended controls for GALXAI. See [SECURITY.md](../SECURITY.md) for vulnerability reporting and the [Security Knowledgebase article](knowledgebase/03-security-and-tenant-isolation.md) for implementation detail.

The current implementation is a local model with in-memory storage and a simulated provider. These controls have not been assessed in a production deployment, and the workspace does not include a managed secret store or deployed tenant-isolation boundary.

## Tenant and credential boundaries

- Bind every shard, pool, run, event, result, and credential operation to a validated tenant identifier.
- Do not pool credentials across tenants. Enforce ownership at both admission and persistence boundaries.
- Store provider credentials only as authenticated encrypted envelopes. Keep root key material out of logs, reports, fixtures, and command-line arguments.
- Use unique nonces for AES-GCM and bind tenant, shard, and credential revision in authenticated additional data.
- Redact secrets in `Debug`, error messages, serialized reports, and test output.

## Execution authority and artifacts

- Treat timeouts after provider transmission as ambiguous. Move the run to `UNKNOWN` and reconcile before retrying.
- Require an atomic execution claim to prevent duplicate work from repeated queue delivery.
- Verify tenant identity, object path, manifest, and content digest when loading durable artifacts.
- Bound request sizes, output buffers, retries, event retention, and shared state.

## CMS Portal Auth, RBAC & Payment Webhooks

- Isolate `AccountKind::Customer` (`cusr_`) from `AccountKind::Staff` (`cadm_`) with OWASP Argon2id password hashes, constant-time unknown-email verification, brute-force lockouts, and per-user session caps (`16`).
- Verify external payment gateway webhooks on raw wire bytes (`Stripe-Signature` with 300s replay tolerance or Adyen Base64 HMAC) in constant time with bounded payload sizes (`<= 256 KiB`) and fail-closed `GALXAI_INTERNAL_SECRET` checks on internal cron endpoints (`/internal/cms/ops/expire-reservations`). Non-`--local` `galxai serve` deployments default `GALXAI_REQUIRE_WEBHOOK_SIGNATURE=1` when unset.
- Enforce SSRF protections (including NAT64/6to4/Teredo/IPv4-translated/zone-ID/octal/hex/shorthand IPv4 blocking), HTML entity-decoded XSS sanitization, `GALXAI_TRUST_FORWARDED_HOST` gating on proxy host headers, `X-Content-Type-Options: nosniff` on SSR HTML, `private, no-store` QR SVG caching, and VDOM tag/URL/prototype sanitization in [`tsx-preview.ts`](../frontend/src/lib/tsx-preview.ts).
- Enforce server-authoritative pricing, atomic single-lock cart checkout, and `Customer` discount/return/exception-queue isolation; see [KB-09](knowledgebase/09-cms-admin-panel-rbac-auth-and-enterprise-ops.md).

## Change and incident handling

- Review cryptography and tenant-boundary changes independently from ordinary refactors.
- Test unauthorized cross-tenant access, malformed identifiers, corrupted manifests, and provider timeout paths.
- Do not run tests against live provider credentials unless the exercise is explicitly authorized and isolated.
- Report exposure privately using [SECURITY.md](../SECURITY.md); rotate or revoke affected credentials through the documented playbook.
