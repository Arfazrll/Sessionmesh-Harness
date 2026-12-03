# Contributing to SessionMesh

We welcome contributions to SessionMesh Core, Provider Adapters, Browser Extension, Dashboard, SDKs, and USP documentation.

## Development Setup
1. Install Rust (1.85+), Node.js (22+), pnpm (10+), and Python (3.10+).
2. Verify Rust workspace:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
3. Verify TypeScript workspace:
   ```bash
   pnpm install
   pnpm -r build
   pnpm -r typecheck
   pnpm -r test
   ```
4. Verify Python SDK:
   ```bash
   PYTHONPATH=sdk/python python -m unittest discover -s sdk/python/tests -v
   ```

## Commit Style
Use Conventional Commits (`feat:`, `fix:`, `docs:`, `security:`, `test:`, `chore:`).

## Security & Provider Ethics
Pull requests that bypass provider authentication, extract cookies/hidden system prompts, or auto-submit prompts on external web AI interfaces without explicit official API support will be rejected.
