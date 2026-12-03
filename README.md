<p align="left">
  <img src="docs/assets/sessionmesh-wordmark.svg" alt="SessionMesh — One session. Any AI. Everywhere." width="360" />
</p>

# SessionMesh

**One session. Any AI. Everywhere.**
**Your context belongs to you.**

SessionMesh is an open-source, local-first universal AI session synchronization harness built with a Rust core, SQLite WAL event store, Manifest V3 browser extension, SvelteKit operations dashboard, Vue 3 public product site, MCP server, and typed SDKs.

It introduces a provider-independent universal session layer—the **Universal Session Protocol (USP v1.0.0)**—so conversations, constraints, shared memory, branches, checkpoints, and artifacts remain owned by the user instead of trapped inside isolated AI provider silos.

---

## Table of Contents

1. [Problem Statement](#1-problem-statement)
2. [Design Philosophy & Explicit Boundaries](#2-design-philosophy--explicit-boundaries)
3. [System Architecture](#3-system-architecture)
4. [Monorepo Structure](#4-monorepo-structure)
5. [Provider Capability Matrix](#5-provider-capability-matrix)
6. [Prerequisites & Installation](#6-prerequisites--installation)
7. [Running Locally](#7-running-locally)
8. [CLI Command Reference](#8-cli-command-reference)
9. [REST API, WebSocket & Universal Session Protocol](#9-rest-api-websocket--universal-session-protocol)
10. [MCP Server & Coding Agent Integrations](#10-mcp-server--coding-agent-integrations)
11. [SDK Usage (TypeScript & Python)](#11-sdk-usage-typescript--python)
12. [Security & Privacy Architecture](#12-security--privacy-architecture)
13. [Testing & Verification](#13-testing--verification)
14. [Measured Benchmarks](#14-measured-benchmarks)
15. [Known Limitations & Roadmap](#15-known-limitations--roadmap)
16. [Contributing & License](#16-contributing--license)

---

## 1. Problem Statement

Modern software engineering and research workflows rarely stay inside a single AI platform. Users move continuously between Claude, ChatGPT, Google Gemini, Microsoft/GitHub Copilot, local Ollama models, and terminal coding agents (Claude Code, Codex, Gemini CLI, OpenCode).

Because every platform stores conversation history, instructions, and uploaded files in its own silo, switching models forces manual copy-paste, repeated system context, lost provenance, and fragmented records.

SessionMesh solves this fragmentation at the infrastructure layer by maintaining a durable, local-first universal session log that adapters read from and compile context out of under explicit user control.

---

## 2. Design Philosophy & Explicit Boundaries

SessionMesh is **infrastructure, not an AI model or chatbot wrapper**. It enforces four distinct synchronization boundaries and never misrepresents injected UI as native vendor history:

| Boundary | Definition | SessionMesh Behavior |
|---|---|---|
| **Shared Session Synchronization** | Replicating normalized USP v1.0.0 events across SessionMesh clients | Persisted transactionally in local SQLite WAL, then broadcast over authenticated WebSocket with cursor replay. |
| **Visible Transcript Capture** | Reading user-visible rendered messages on supported AI web apps | Performed via Manifest V3 adapters with fallback DOM selectors. Never reads cookies, auth tokens, or private endpoints. |
| **Model Context Synchronization** | Compiling universal history into a provider-compatible context package | Filtered by policy, privacy exclusions, secret redaction, and prompt-injection delimiters. Prepared in browser editors without auto-submitting by default. |
| **Native Provider History / Model State** | Mutating vendor server history or reading internal KV caches / hidden system prompts | Not attempted unless explicitly supported by an official provider API. |

---

## 3. System Architecture

```text
Presentation & Client Layer
├── apps/website            Vue 3 + TypeScript public site & deterministic /preview simulator
├── apps/dashboard          SvelteKit + Tailwind local 15-view management console
├── apps/browser-extension  WXT + Svelte Manifest V3 extension (Shadow DOM sidebar + IndexedDB queue)
├── crates/cli              Native `sessionmesh` CLI binary
├── crates/mcp              JSON-RPC 2.0 MCP stdio server (10 scoped tools)
└── packages/*, sdk/python  TypeScript SDK, Provider Adapter SDK, Python SDK

Integration & Adapter Layer
├── adapters/chatgpt        chatgpt-web DOM adapter
├── adapters/claude         claude-web DOM adapter
├── adapters/gemini         gemini-web DOM adapter
├── adapters/copilot        copilot-web DOM adapter (copilot.microsoft.com & github.com/copilot)
└── crates/adapters         OpenAI, Anthropic, Google Gemini, GitHub Models, Ollama, OpenAI-compatible

Harness Core (127.0.0.1:4180)
├── crates/protocol         USP v1.0.0 envelopes (28 event types), canonical SHA-256, JSON + MessagePack
├── crates/core             Runtime, Tokio event bus, dead-letter buffer, .sessionmesh archive engine
├── crates/context          Context Compiler (7 policies, token budgets, indirect prompt-injection framing)
├── crates/security         XChaCha20-Poly1305 vault, Argon2id KDF, Bearer auth, Origin allowlist, redactor
├── crates/api              Axum /api/v1 REST + OpenAPI 3.1 + authenticated WebSocket
└── crates/relay            Optional self-hosted zero-knowledge E2EE cross-device relay

Local-First Persistence
├── crates/storage          24-table normalized SQLite WAL schema + FTS5 shared memory index
└── crates/artifacts        Content-addressable SHA-256 disk store with gzip compression & quotas
```

Detailed architectural documents:
- [ARCHITECTURE.md](ARCHITECTURE.md)
- [docs/DATABASE_SCHEMA.md](docs/DATABASE_SCHEMA.md) (full 24-table inventory and Mermaid ERD)
- [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md)
- [docs/ADR/](docs/ADR/ADR-001-local-first-sqlite-wal.md)
- [protocol/specification/USP-v1.md](protocol/specification/USP-v1.md)

---

## 4. Monorepo Structure

```text
Sessionmesh-Harness/
├── crates/
│   ├── protocol/           USP v1.0.0 data model, validation, canonical hashing, MessagePack
│   ├── security/           XChaCha20-Poly1305 vault, Argon2id, secret redaction, origin validation
│   ├── storage/            SQLite WAL event store, projections, branching, checkpoints, FTS5 memory
│   ├── context/            Context Compiler (7 policies, token budgeting, prompt-injection safety)
│   ├── artifacts/          SHA-256 content-addressable blob storage, compression, GC
│   ├── adapters/           Provider trait, capability negotiation, official & local API adapters
│   ├── core/               SessionMeshRuntime, event bus, workspace orchestration, archive export/import
│   ├── api/                Axum /api/v1 HTTP + WebSocket server, rate limiter, OpenAPI spec
│   ├── mcp/                Scoped JSON-RPC 2.0 MCP stdio server
│   ├── relay/              Optional zero-knowledge XChaCha20-Poly1305 relay server
│   └── cli/                `sessionmesh` CLI entrypoint
├── apps/
│   ├── website/            Public Vue 3 + TypeScript + Tailwind website and /preview simulator
│   ├── dashboard/          Local SvelteKit 15-view operations dashboard & Universal Workspace
│   └── browser-extension/  Manifest V3 WXT + Svelte browser extension (Chrome / Edge)
├── adapters/
│   ├── chatgpt/            @sessionmesh/adapter-chatgpt
│   ├── claude/             @sessionmesh/adapter-claude
│   ├── gemini/             @sessionmesh/adapter-gemini
│   └── copilot/            @sessionmesh/adapter-copilot
├── packages/
│   ├── protocol-types/     @sessionmesh/protocol-types
│   ├── provider-adapter-sdk/ @sessionmesh/provider-adapter-sdk
│   └── typescript-sdk/     @sessionmesh/sdk
├── sdk/
│   └── python/             Zero-dependency Python client SDK + unittest suite
├── protocol/
│   ├── specification/      USP-v1.md
│   ├── schemas/            JSON Schema 2020-12 definitions
│   └── examples/           Cross-provider handoff event sequences
├── migrations/             0001_initial_schema.sql
├── benchmarks/             Release Rust benchmark runner (`sessionmesh-bench`)
├── tests/
│   ├── fixtures/           Deterministic Claude, Gemini, ChatGPT, and Copilot HTML fixtures
│   └── browser/            Scenario A live runtime E2E test & Playwright spec
├── docker/                 Optional Dockerfile & root docker-compose.yml
└── docs/                   Benchmarks, threat model, capability matrix, MCP, SDK, ADRs
```

---

## 5. Provider Capability Matrix

Every provider declares explicit capability flags negotiated via `POST /api/v1/providers/:id/negotiate`. Full matrix: [docs/PROVIDER_CAPABILITY_MATRIX.md](docs/PROVIDER_CAPABILITY_MATRIX.md).

| Provider ID | Surface | Status | Capture | Context Preparation | Direct API Submit | Native History Mutation | Offline Support |
|---|---|---|---|---|---|---|---|
| `claude-web` | Browser (`claude.ai`) | Experimental | Visible DOM | Editor prep (no auto-submit) | No | No | IndexedDB queue |
| `chatgpt-web` | Browser (`chatgpt.com`) | Experimental | Visible DOM | Editor prep (no auto-submit) | No | No | IndexedDB queue |
| `gemini-web` | Browser (`gemini.google.com`) | Experimental | Visible DOM | Editor prep (no auto-submit) | No | No | IndexedDB queue |
| `copilot-web` | Browser (`copilot.microsoft.com`, `github.com/copilot`) | Experimental | Visible DOM | Editor prep (no auto-submit) | No | No | IndexedDB queue |
| `openai-api` | Official API | Implemented | Direct + SSE | Native messages payload | Yes | No | No |
| `anthropic-api` | Official API | Implemented | Direct + SSE | Native messages payload | Yes | No | No |
| `gemini-api` | Official API | Implemented | Direct | Native contents payload | Yes | No | No |
| `github-models-api` | Official API (`models.github.ai/inference`) | Implemented | Direct + SSE | OpenAI-compatible payload | Yes | No | No |
| `ollama` | Local API (`127.0.0.1:11434`) | Implemented | Local NDJSON | Local messages payload | Yes | No | Full offline |
| `openai-compatible` | Local / Remote API | Implemented | Direct + SSE | OpenAI-compatible payload | Yes | No | When local |
| `fixture-alpha`, `fixture-beta` | Test Fixtures | Implemented | Deterministic | Deterministic | Yes | No | Full offline |

---

## 6. Prerequisites & Installation

The default installation runs natively without Docker, Redis, PostgreSQL, or cloud accounts.

### Required Toolchains
- **Rust**: 1.85+ (`rustc`, `cargo`, `rustfmt`, `clippy`)
- **Node.js**: 22+
- **pnpm**: 10+ (or 11+)
- **Python**: 3.10+ (optional, only for Python SDK)

### Clone & Install Dependencies

```bash
git clone https://github.com/Arfazrll/Sessionmesh-Harness.git
cd Sessionmesh-Harness

# Install all workspace JavaScript/TypeScript packages (website, dashboard, extension, SDKs, adapters)
pnpm install

# Build the Rust CLI & local runtime binary
cargo build --release -p sessionmesh-cli
```

---

## 7. Running Locally

### A. Public Product Website (Vue 3 + Interactive `/preview` Simulator)

Runs completely standalone in the browser with no backend required:

```bash
pnpm --filter @sessionmesh/website dev
```

Open `http://localhost:4174` (routes: `/`, `/preview`, `/architecture`, `/developers`, `/about`, `/roadmap`).

To preview the production static bundle instead:

```bash
pnpm --filter @sessionmesh/website build
pnpm --filter @sessionmesh/website preview
```

### B. Local Rust Core Runtime (API + WebSocket + SQLite WAL)

```bash
# Windows PowerShell
.\target\release\sessionmesh.exe init
.\target\release\sessionmesh.exe config --show-token
.\target\release\sessionmesh.exe start

# macOS / Linux
./target/release/sessionmesh init
./target/release/sessionmesh config --show-token
./target/release/sessionmesh start
```

The local runtime binds to `http://127.0.0.1:4180/api/v1` and `ws://127.0.0.1:4180/api/v1/ws`.

### C. Local 15-View Operations Dashboard (SvelteKit)

Run in development mode alongside `sessionmesh start`:

```bash
pnpm --filter @sessionmesh/dashboard dev
```

Open `http://localhost:5173`, navigate to **Settings**, and paste your bearer token from `sessionmesh config --show-token`.

Or serve the compiled static dashboard directly from the Rust runtime on port `4180`:

```bash
pnpm --filter @sessionmesh/dashboard build
./target/release/sessionmesh start --dashboard-dir apps/dashboard/build
```

### D. Browser Extension (Chrome / Microsoft Edge / Chromium MV3)

```bash
pnpm -r build
```

1. Open `chrome://extensions` (or `edge://extensions`).
2. Enable **Developer mode**.
3. Click **Load unpacked** and select `apps/browser-extension/.output/chrome-mv3`.
4. Open the SessionMesh popup, paste your bearer token from `sessionmesh config --show-token`, select or create a universal session, and open `claude.ai`, `chatgpt.com`, `gemini.google.com`, `copilot.microsoft.com`, or `github.com/copilot`.

### E. Optional Self-Hosted E2EE Relay & Docker

```bash
# Native relay binary
./target/release/sessionmesh relay serve --host 127.0.0.1 --port 4181

# Optional Docker Compose (runtime + relay profile)
docker compose --profile relay up --build
```

---

## 8. CLI Command Reference

All commands support `--json` for machine-readable output and `--data-dir <PATH>` to isolate local state.

```bash
sessionmesh init                                          # Initialize SQLite WAL DB, artifact store & auth token
sessionmesh start [--host 127.0.0.1] [--port 4180]        # Start local HTTP/WebSocket harness
sessionmesh stop                                          # Stop running daemon recorded in PID file
sessionmesh status                                        # Check API reachability, DB integrity & counts
sessionmesh doctor                                        # Run diagnostics on DB, vault, providers & connectivity
sessionmesh providers                                     # Display registered providers & readiness

sessionmesh session create "<title>" [--instructions "..."]
sessionmesh session list [--query "<text>"]
sessionmesh session inspect <session-id>
sessionmesh session connect <session-id> <provider-id> [--native-conversation-id <id>]
sessionmesh session disconnect <session-id> <provider-id>
sessionmesh session fork <session-id> <branch-name> [--from-message <msg-id>]
sessionmesh session export <session-id> --output backup.sessionmesh
sessionmesh session import backup.sessionmesh
sessionmesh session delete <session-id>

sessionmesh context inspect <session-id>
sessionmesh context compile <session-id> --target gemini-web --policy full --budget 8192

sessionmesh sync status
sessionmesh sync replay <session-id> --after-seq 0

sessionmesh artifact list [--session-id <id>]
sessionmesh artifact add <file-path> --session-id <id> --mime text/markdown

sessionmesh memory list [--session-id <id>] [--search "<query>"]
sessionmesh memory add "<title>" "<content>" --scope project --category decision

sessionmesh logs [--limit 50]
sessionmesh config [--show-token] [--set key=value]
sessionmesh mcp serve
sessionmesh relay serve [--host 127.0.0.1] [--port 4181]
sessionmesh completions <bash|zsh|fish|powershell>
```

---

## 9. REST API, WebSocket & Universal Session Protocol

All endpoints are versioned under `/api/v1` and documented in live OpenAPI 3.1 format at `GET /api/v1/openapi.json`.

- **Authentication**: `Authorization: Bearer <token>` on all routes except `/api/v1/health` and `/api/v1/openapi.json`.
- **Origin Validation**: Strict allowlist (`127.0.0.1`, `localhost`, `chrome-extension://`, `moz-extension://`).
- **Key Endpoints**:
  - `GET /api/v1/health`, `GET /api/v1/openapi.json`
  - `GET/POST /api/v1/sessions`, `GET/PATCH/DELETE /api/v1/sessions/{id}`, `POST /api/v1/sessions/{id}/clone`
  - `GET /api/v1/sessions/{id}/messages`, `PATCH /api/v1/messages/{id}/privacy`, `GET /api/v1/messages/search`
  - `GET/POST /api/v1/sessions/{id}/branches`, `GET/POST /api/v1/sessions/{id}/checkpoints`, `POST /api/v1/checkpoints/{id}/restore`
  - `GET /api/v1/providers`, `POST/DELETE /api/v1/providers/{id}/credentials`, `POST /api/v1/providers/{id}/negotiate`
  - `POST /api/v1/sessions/{id}/connect`, `POST /api/v1/sessions/{id}/disconnect`, `GET /api/v1/sessions/{id}/mappings`
  - `POST /api/v1/events`, `GET /api/v1/sessions/{id}/events`, `GET /api/v1/sync/status`, `POST /api/v1/sync/pause`
  - `POST /api/v1/sessions/{id}/context/compile`, `POST /api/v1/sessions/{id}/context/handoff`
  - `POST /api/v1/sessions/{id}/workspace/send`, `POST /api/v1/sessions/{id}/workspace/compare`
  - `GET/POST /api/v1/memory`, `GET /api/v1/memory/search`, `PATCH/DELETE /api/v1/memory/{id}`
  - `GET/POST /api/v1/artifacts`, `GET /api/v1/artifacts/{id}/content`
  - `GET /api/v1/sessions/{id}/export`, `POST /api/v1/sessions/import`
  - `GET /api/v1/ws?token=<TOKEN>&session_id=<UUID>&after_seq_pk=0` (cursor replay + heartbeat)

USP v1.0.0 schemas live in [protocol/schemas/](protocol/schemas/event-envelope.schema.json) and [protocol/specification/USP-v1.md](protocol/specification/USP-v1.md).

---

## 10. MCP Server & Coding Agent Integrations

`sessionmesh mcp serve` runs a JSON-RPC 2.0 MCP server over stdio exposing 10 scoped tools (`list_sessions`, `get_session_context`, `search_messages`, `compile_context`, `list_memory`, `add_memory`, `list_artifacts`, `read_artifact`, `list_providers`, `create_branch`) without unrestricted filesystem access.

### VS Code / GitHub Copilot (`.vscode/mcp.json`)

```json
{
  "servers": {
    "sessionmesh": {
      "type": "stdio",
      "command": "sessionmesh",
      "args": ["mcp", "serve"]
    }
  }
}
```

### Claude Code / Gemini CLI / OpenCode (`mcp.json`)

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

Additional agent configs (including Codex TOML): [docs/MCP_INTEGRATION.md](docs/MCP_INTEGRATION.md).

---

## 11. SDK Usage (TypeScript & Python)

### TypeScript (`@sessionmesh/sdk`)

```ts
import { SessionMeshClient } from "@sessionmesh/sdk";

const sm = new SessionMeshClient({
  baseUrl: "http://127.0.0.1:4180",
  token: process.env.SESSIONMESH_AUTH_TOKEN!,
});

const { session } = await sm.createSession({ title: "Architecture Sync" });
const compiled = await sm.compileContext(session.session_id, {
  target_provider: "gemini-api",
  policy: "full",
  token_budget: 8192,
});
```

### Python (`sdk/python`)

```python
from sessionmesh import SessionMeshClient

sm = SessionMeshClient(token="sm_admin_...", base_url="http://127.0.0.1:4180")
created = sm.create_session(title="Architecture Sync")
compiled = sm.compile_context(created["session"]["session_id"], target_provider="openai-api")
```

---

## 12. Security & Privacy Architecture

- **Loopback Isolation**: Default bind is `127.0.0.1:4180` with constant-time 256-bit Bearer authentication, Origin allowlist validation, bounded request sizes (`16 MiB` HTTP, `2 MiB` WebSocket), rate limiting, and strict CSP headers.
- **Encrypted Credential Storage**: Provider API keys are encrypted locally with XChaCha20-Poly1305 (`<data_dir>/secrets/credentials.enc.json`) and never stored in plaintext SQLite tables, audit logs, or `.sessionmesh` exports.
- **Secret Redaction**: Automated redaction strips OpenAI (`sk-...`), Anthropic (`sk-ant-...`), Google (`AIza...`), GitHub (`ghp_...`, `github_pat_...`), AWS keys, Bearer tokens, and private key blocks.
- **Indirect Prompt-Injection Mitigation**: Context Compiler separates user `shared_instructions` from historical cross-provider assistant outputs, neutralizing boundary tag spoofing.
- **End-to-End Encrypted Relay**: Optional cross-device sync via `sessionmesh-relay` forwards only opaque XChaCha20-Poly1305 ciphertexts.
- **Explicit Non-Claims**: Plaintext context explicitly authorized by the user and sent to a destination AI provider is visible to that provider under its own terms.

Full threat matrix: [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md).

---

## 13. Testing & Verification

```bash
# Rust formatting, lints & full workspace tests (unit + acceptance Scenarios B, C, D, E)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# TypeScript workspace build, typecheck & unit tests (packages, adapters, extension, dashboard, website)
pnpm -r build
pnpm -r typecheck
pnpm -r test

# Scenario A end-to-end browser-fixture test over real compiled Rust runtime & WebSocket
# Exercises Claude -> Gemini -> ChatGPT -> Copilot adapters on deterministic HTML fixtures
cargo build -p sessionmesh-cli
node --test tests/browser/scenario-a.test.mjs

# Public website ESLint + Playwright E2E + responsive/a11y verification
pnpm --filter @sessionmesh/website lint
pnpm --filter @sessionmesh/website test:e2e

# Python SDK tests
PYTHONPATH=sdk/python python -m unittest discover -s sdk/python/tests -v
```

---

## 14. Measured Benchmarks

Measured on Windows `x86_64-pc-windows-msvc` with Rust `1.99.1` (`cargo run --release -p sessionmesh-bench`, 500 individual ACID SQLite WAL transactions + live Tokio broadcast propagation):

| Workload Metric | Measured Value | Target / Notes |
|---|---|---|
| Cold startup (SQLite WAL + migrations + vault + registry) | `99.63 ms` | Native single-binary startup |
| Sustained event throughput | `825.4 events/sec` | Per-event ACID SQLite WAL commit |
| Local event propagation p50 | `0.89 ms` | Commit + broadcast delivery |
| Local event propagation p95 | `1.68 ms` | Engineering target `< 200 ms` |
| Local event propagation p99 | `11.99 ms` | Includes WAL checkpoint overhead |
| Context compilation (500 messages, full policy) | `15.52 ms` | Includes redaction & delimiter escaping |
| SQLite ordered message retrieval (500 messages) | `7.11 ms` | Indexed `(session_id, branch_id, logical_clock, sequence)` |
| Artifact write / deduplication hit (64 KiB) | `20.21 ms` / `2.00 ms` | SHA-256 + gzip |
| Export / import `.sessionmesh` archive (500 messages) | `33.00 ms` / `644.40 ms` | Secret stripping + SHA-256 verification |

Full benchmark methodology: [docs/BENCHMARKS.md](docs/BENCHMARKS.md).

---

## 15. Known Limitations & Roadmap

- **Browser DOM Drift**: Third-party web AI DOM structures (`claude.ai`, `chatgpt.com`, `gemini.google.com`, `copilot.microsoft.com`, `github.com/copilot`) change periodically. Adapters provide multi-selector fallback chains and diagnostics, and automated CI verifies deterministic HTML fixtures rather than live personal accounts.
- **Local Checkpoints**: Restoring a checkpoint creates a non-destructive SessionMesh local branch and cannot roll back server-side history inside external AI providers.
- **OS Keychain Backend**: Credentials currently use the local XChaCha20-Poly1305 vault with key rotation; OS-native keychain integration (Windows Credential Manager, macOS Keychain, Linux Secret Service) is tracked as an upcoming enhancement.
- **Firefox MV3**: WXT Firefox target configuration is supported; field testing has focused on Chrome and Edge MV3 first.

See [docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md) and [CHANGELOG.md](CHANGELOG.md) for current release readiness.

---

## 16. Contributing & License

Contributions are welcome across Rust core crates, provider adapters ([docs/ADAPTER_SDK.md](docs/ADAPTER_SDK.md)), browser extension improvements, SDKs, and documentation. See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md), and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

SessionMesh is an independent open-source project licensed under the [Apache License 2.0](LICENSE) and is not affiliated with Anthropic, OpenAI, Google, or Microsoft.
