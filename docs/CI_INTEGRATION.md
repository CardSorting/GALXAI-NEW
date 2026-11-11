<!-- [LAYER: UI] -->
# CI Integration

The repository’s canonical CI workflow is [`.github/workflows/ci.yml`](../.github/workflows/ci.yml). It checks formatting, Rust tests, Clippy diagnostics, strict Joyzoning conformance, documentation integrity, and the portable Trinity self-test. Clippy warnings are currently advisory; CI surfaces them while the repository reduces its existing warning backlog.

## Local equivalent

```bash
npm run verify
```

The command fails on the first unsuccessful gate. Run a focused command from [Getting Started](GETTING_STARTED.md) to diagnose the failure, then rerun the complete verification.

## Pull request policy

Pull requests should target `main`, pass all CI jobs, include the completed checklist, and update documentation for behavior or architecture changes. Repository branch protection is an owner-controlled GitHub setting; the project documentation does not claim that a particular setting is currently enabled.
