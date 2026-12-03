# Changelog

## [0.1.0] - 2026-12-03
### Added
- Universal Session Protocol (USP v1.0.0) specification, JSON Schemas, and canonical SHA-256 event hashing.
- Local-first Rust core workspace (`protocol`, `security`, `storage`, `context`, `artifacts`, `adapters`, `core`, `api`, `mcp`, `relay`, `cli`, `benchmarks`).
- SQLite WAL 24-table event store with transactional projections, idempotency deduplication, logical clocks, and FTS5 shared memory search.
- Context Compiler supporting 7 context policies, prompt-injection delimiter neutralization, secret redaction, and explicit estimated vs actual token tracking.
- Official API adapters (OpenAI, Anthropic, Google Gemini), local Ollama & OpenAI-compatible adapters, and honest browser adapter descriptors.
- Manifest V3 WXT/Svelte browser extension with Shadow DOM sidebar, IndexedDB offline queue, and modular ChatGPT/Claude/Gemini adapters.
- SvelteKit + Tailwind + Lucide web dashboard covering all 15 views with live WebSocket streaming.
- Official TypeScript SDK, zero-dependency Python SDK, Provider Adapter SDK, MCP JSON-RPC 2.0 stdio server, and optional E2EE zero-knowledge relay.
- `.sessionmesh` portable archive export/import with SHA-256 integrity checks and automatic secret stripping.
