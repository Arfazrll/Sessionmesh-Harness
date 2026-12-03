# SessionMesh Release Checklist

- [x] `cargo fmt --all -- --check` passes cleanly
- [x] `cargo clippy --workspace --all-targets -- -D warnings` passes with zero warnings
- [x] `cargo test --workspace` passes (all unit, storage, security, MCP, relay, core, and acceptance scenarios B–E)
- [x] `pnpm -r build` builds all packages, adapters, WXT Chrome MV3 extension, and SvelteKit static dashboard
- [x] `pnpm -r typecheck` passes across all TypeScript packages, adapters, extension, and dashboard
- [x] `pnpm -r test` passes
- [x] `node --test tests/browser/scenario-a.test.mjs` passes (Scenario A deterministic fixture sync over live Rust runtime & WebSocket)
- [x] `PYTHONPATH=sdk/python python -m unittest discover -s sdk/python/tests -v` passes
- [x] `cargo run --release -p sessionmesh-bench` confirms p95 propagation latency < 200 ms (`1.68 ms` measured)
- [x] License (`Apache-2.0`), `THREAT_MODEL.md`, `PROVIDER_CAPABILITY_MATRIX.md`, `DATABASE_SCHEMA.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md` verified
- [ ] Manual live-account verification on `chatgpt.com`, `claude.ai`, `gemini.google.com` with freshly loaded MV3 extension (requires user's real browser accounts)
- [ ] Tag release (`v0.1.0`) and publish signed binaries + SHA256SUMS via `.github/workflows/release.yml` (requires explicit maintainer authorization)
