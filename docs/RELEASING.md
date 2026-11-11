<!-- [LAYER: UI] -->
# Releasing

This checklist applies to source releases. It does not deploy workers or connect live provider credentials.

## Prepare

1. Review the change set and update `CHANGELOG.md`.
2. Update `Cargo.toml` version and `Cargo.lock` together when preparing a new crate release.
3. Confirm `README.md`, `docs/PROJECT_MAP.md`, API reference, and relevant operational documentation match the release.
4. Run `npm run verify` from a clean checkout.
5. Confirm the strict Joyzoning and docs checks pass and inspect any non-blocking advisories.
6. Review dependencies, licenses, secrets, generated data, and the package contents.

## Publish

Tag the reviewed commit using the repository’s version convention only after maintainers approve the release. Publish release notes from the changelog and identify any migration, security, or known limitation. Record the tag and verification evidence in the release entry.

## After release

Verify the published source and artifacts, monitor issues, and record corrections in `CHANGELOG.md`. Any operational deployment requires a separate reviewed plan, rollback path, and production readiness evidence.
