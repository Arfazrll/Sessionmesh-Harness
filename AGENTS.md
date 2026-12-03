# AGENTS.md — SessionMesh Engineering Guidelines

## Project Identity
SessionMesh ("One Session. Any AI. Everywhere.") is a local-first universal AI session synchronization harness built with a Rust core (`crates/`), TypeScript/SvelteKit dashboard (`apps/dashboard`), WXT/Svelte Manifest V3 browser extension (`apps/browser-extension`), provider adapters (`adapters/`), SDKs (`packages/`, `sdk/python`), and the Universal Session Protocol (`protocol/`).

## Invariants
1. **User ownership & consent**: Never auto-submit prompts to external browser providers by default. Never extract cookies, private auth tokens, or hidden provider system prompts.
2. **Honest capability boundaries**: Distinguish between shared session sync, visible transcript capture, compiled context transfer, and native provider sync. Never misrepresent overlay UI as native provider messages.
3. **Event-sourced durability**: Persist acknowledged events in SQLite WAL transactions before broadcasting or reporting success. Guarantee effectively-once semantics via `idempotency_key` and `event_id` deduplication.
4. **Security by default**: Bind local HTTP/WS to `127.0.0.1`, enforce bearer token auth + origin allowlist, redact secrets from logs/exports, and keep API credentials out of plaintext SQLite rows and `.sessionmesh` archives.
5. **No fabricated data**: Never mock dashboard metrics or report unexecuted tests as passed. Clearly separate deterministic fixture tests from live provider tests.

## Common Commands
- Rust check & test: `cargo fmt --check`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`
- CLI: `cargo run -p sessionmesh-cli -- --help`
- TypeScript workspace: `pnpm install`, `pnpm -r typecheck`, `pnpm -r test`, `pnpm -r build`
- Python SDK tests: `python -m unittest discover -s sdk/python/tests`
