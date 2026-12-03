<p align="center">
  <img src="docs/assets/sessionmesh-wordmark.svg" alt="SessionMesh — One Session. Any AI. Everywhere." width="360" />
</p>

# SessionMesh

**One Session. Any AI. Everywhere.**

SessionMesh is an open-source, **local-first universal AI session synchronization harness** built in Rust, TypeScript, SvelteKit, and Manifest V3. It solves AI session fragmentation by letting users share, synchronize, compile, transfer, branch, checkpoint, and port conversations, shared memory, and artifacts across ChatGPT, Claude, Google Gemini, Ollama, OpenAI-compatible endpoints, CLI tools, and MCP agents — without a mandatory cloud account.

> **Philosophy:** AI sessions belong to users, not AI providers.

---

## Core Capabilities & Honest Boundaries

SessionMesh strictly separates four synchronization layers and never misrepresents injected overlay UI as native provider messages:

1. **Shared Session Synchronization** — Append-only USP v1.0.0 event sourcing in SQLite WAL with deterministic `(logical_clock, sequence, event_id)` ordering, idempotency deduplication, and authenticated WebSocket distribution.
2. **Visible Transcript Capture (Browser-Native Mode)** — Manifest V3 WXT/Svelte extension with Shadow DOM sidebar and IndexedDB offline queue for `chatgpt.com`, `claude.ai`, and `gemini.google.com`. No cookie scraping, no private undocumented endpoints, and **no automatic prompt submission by default**.
3. **Model Context Synchronization (Context Compiler)** — Compiles universal sessions with 7 context policies (`full`, `incremental`, `recent_messages`, `selective`, `relevant`, `summarized`, `custom`), explicit token budget estimates, per-message privacy exclusions, secret redaction, and indirect prompt-injection delimiter neutralization.
4. **Universal Workspace & Local AI Mode** — Official API adapters (OpenAI, Anthropic, Google Gemini), 100% offline Ollama, OpenAI-compatible local endpoints, streaming deltas, parallel model comparison, non-destructive DAG branching, checkpoints, content-addressable SHA-256 artifacts, SQLite FTS5 shared memory, `.sessionmesh` portable archives, MCP JSON-RPC 2.0 server, and optional zero-knowledge XChaCha20-Poly1305 relay.

---

## Architecture

See [ARCHITECTURE.md](ARCHITECTURE.md), [docs/DATABASE_SCHEMA.md](docs/DATABASE_SCHEMA.md), [protocol/specification/USP-v1.md](protocol/specification/USP-v1.md), and [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md).

```
Browser Extension (MV3 / WXT / Svelte) ──┐
SvelteKit Dashboard (15 Views) ──────────┼──► Rust Core Runtime (127.0.0.1:4180)
CLI (sessionmesh) & MCP Server ──────────┤      ├── Axum /api/v1 REST + Auth WebSocket
TypeScript / Python / Rust SDKs ─────────┘      ├── Context Compiler & Security Vault (XChaCha20-Poly1305)
                                                ├── SQLite WAL + FTS5 Event Store (24 tables)
                                                ├── Content-Addressable Artifact Store (SHA-256)
                                                └── Official & Local API Adapters + Optional E2EE Relay
```

---

## Quick Start (Native Local-First — No Docker Required)

### Prerequisites
- Rust 1.85+ (`cargo`)
- Node.js 22+ & `pnpm` 10+
- Python 3.10+ (optional, for Python SDK)

### 1. Initialize & Start Local Runtime
```bash
cargo build --release -p sessionmesh-cli
./target/release/sessionmesh init
./target/release/sessionmesh config --show-token
./target/release/sessionmesh start
```

### 2. Launch the Web Dashboard (15 Views)
```bash
pnpm install
pnpm -r build
pnpm --filter @sessionmesh/dashboard dev
# Or serve the built static dashboard directly from the Rust runtime:
./target/release/sessionmesh start --dashboard-dir apps/dashboard/build
```

### 3. Load the Browser Extension (Chrome / Edge / Chromium)
1. Build the extension: `pnpm --filter @sessionmesh/browser-extension build`
2. Open `chrome://extensions` → enable **Developer Mode** → **Load unpacked** → select `apps/browser-extension/.output/chrome-mv3`.
3. Open the popup, paste your local token from `sessionmesh config --show-token`, select or create a universal session, and open `claude.ai`, `gemini.google.com`, or `chatgpt.com`.

### 4. Connect Claude Code / Codex / Gemini CLI / OpenCode via MCP
```json
{
  "mcpServers": {
    "sessionmesh": {
      "command": "sessionmesh",
      "args": ["mcp", "serve"]
    }
  }
}
```
See [docs/MCP_INTEGRATION.md](docs/MCP_INTEGRATION.md) for all agent configs.

---

## Reproducible Cross-Provider Handoff Demo (Deterministic Fixtures)

Run Scenario A end-to-end against the real compiled Rust runtime, WebSocket server, Context Compiler, and browser adapters over deterministic Claude, Gemini, and ChatGPT HTML fixtures:

```bash
cargo build -p sessionmesh-cli
pnpm -r build
node --test tests/browser/scenario-a.test.mjs
```

Steps verified automatically (clearly labeled as deterministic HTML fixtures, not live external provider accounts):
1. Starts real `sessionmesh` local runtime with SQLite WAL.
2. Connects `claude-web`, `gemini-web`, and `chatgpt-web` mappings to one universal session.
3. Captures Claude fixture user & assistant messages → persists in SQLite → broadcasts over WebSocket to Gemini listener.
4. Compiles context for Gemini, records user-authorized handoff, prepares Gemini editor without auto-submitting, and captures Gemini's continuation.
5. Compiles combined Claude + Gemini context for ChatGPT, prepares ChatGPT editor, captures ChatGPT's response, and verifies all 6 messages in one unified session.

---

## Supported Provider Matrix

See the full 15-capability matrix in [docs/PROVIDER_CAPABILITY_MATRIX.md](docs/PROVIDER_CAPABILITY_MATRIX.md).

| Provider | Kind | Capture | Context Prep | Direct API | Offline |
|---|---|---|---|---|---|
| ChatGPT Web (`chatgpt-web`) | Browser | Yes | Yes (no auto-submit) | No | Queue |
| Claude Web (`claude-web`) | Browser | Yes | Yes (no auto-submit) | No | Queue |
| Google Gemini Web (`gemini-web`) | Browser | Yes | Yes (no auto-submit) | No | Queue |
| Microsoft / GitHub Copilot Web (`copilot-web`) | Browser | Yes | Yes (no auto-submit) | No | Queue |
| OpenAI (`openai-api`) | Official API | Yes | Yes | Yes (SSE) | No |
| GitHub Models / Copilot (`github-models-api`) | Official API | Yes | Yes | Yes (SSE) | No |
| Anthropic (`anthropic-api`) | Official API | Yes | Yes | Yes (SSE) | No |
| Google Gemini (`gemini-api`) | Official API | Yes | Yes | Yes | No |
| Ollama (`ollama`) | Local API | Yes | Yes | Yes (NDJSON) | **Yes** |
| OpenAI-Compatible (`openai-compatible`) | Local/Remote | Yes | Yes | Yes (SSE) | Local |

---

## Verified Benchmarks (Measured, Not Estimated)

Measured on Windows x86_64 (`cargo run --release -p sessionmesh-bench`, 500 ACID SQLite WAL events):
- **Event propagation p50 / p95 / p99**: `0.89 ms` / **`1.68 ms`** / `11.99 ms` (target: p95 < 200 ms)
- **Sustained event throughput**: `825.4 events/sec`
- **Cold startup**: `99.63 ms`
- **Context Compiler (500 messages)**: `15.52 ms`
- **500-message `.sessionmesh` export / import**: `33.0 ms` / `644.4 ms`

Full report: [docs/BENCHMARKS.md](docs/BENCHMARKS.md).

---

## Security Model
- Loopback-only default bind (`127.0.0.1:4180`), mandatory 256-bit Bearer token auth, strict Origin allowlist, rate limiting, and CSP headers.
- API keys stored in local **XChaCha20-Poly1305** encrypted vault (never plaintext SQLite rows or `.sessionmesh` exports).
- Secret redaction engine strips OpenAI/Anthropic/Google/GitHub/AWS keys and private key blocks from exports, logs, and compiled contexts.
- Optional self-hosted cross-device relay (`sessionmesh relay serve`) handles opaque XChaCha20-Poly1305 ciphertexts only.
- Full threat analysis: [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md).

---

## Known Limitations
- Browser DOM selectors on `chatgpt.com`, `claude.ai`, and `gemini.google.com` can drift when providers change markup; adapters include multi-selector fallback chains and health diagnostics.
- Live end-to-end testing against external web provider accounts requires real user browser sessions; automated CI verifies deterministic HTML fixtures.
- Checkpoints restore SessionMesh-managed local branches and cannot roll back remote provider server history.
- Cross-provider prompt handoff necessarily makes explicitly user-authorized plaintext visible to the destination AI provider.

---

## License

Licensed under the [Apache License 2.0](LICENSE).
