<!-- [LAYER: UI] -->
# CI Integration

The repository’s canonical CI workflow is [`.github/workflows/ci.yml`](../.github/workflows/ci.yml). It checks formatting (`cargo fmt --all -- --check`), Rust tests (`cargo test`), strict Clippy diagnostics (`cargo clippy --all-targets --all-features -- -D warnings`), strict Joyzoning conformance, documentation integrity (`npm run docs:check`), the portable Trinity self-test, the companion `HEAV3NS-PRESS` crate (`npm run verify:press`), the Studio frontend (`npm run verify:frontend`), and Cloudflare Worker typechecking + edge commerce/email unit tests (`npm run verify:worker`).

## Local equivalent

```bash
npm run verify
npm run verify:press
npm run verify:frontend
npm run verify:worker
```

The command fails on the first unsuccessful gate. Run a focused command from [Getting Started](GETTING_STARTED.md) to diagnose the failure, then rerun the complete verification.

## Pull request policy

Pull requests should target `main`, pass all CI jobs, include the completed checklist, and update documentation for behavior or architecture changes. Repository branch protection is an owner-controlled GitHub setting; the project documentation does not claim that a particular setting is currently enabled.
