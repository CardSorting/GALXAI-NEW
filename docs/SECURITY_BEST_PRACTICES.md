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

## Change and incident handling

- Review cryptography and tenant-boundary changes independently from ordinary refactors.
- Test unauthorized cross-tenant access, malformed identifiers, corrupted manifests, and provider timeout paths.
- Do not run tests against live provider credentials unless the exercise is explicitly authorized and isolated.
- Report exposure privately using [SECURITY.md](../SECURITY.md); rotate or revoke affected credentials through the documented playbook.
