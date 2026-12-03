# SessionMesh Architecture Overview

```mermaid
flowchart TB
    subgraph Presentation["Presentation Layer"]
        EXT["Browser Extension (WXT / Svelte / MV3)\nShadow DOM Sidebar + IndexedDB Offline Queue"]
        DASH["Web Dashboard (SvelteKit / Tailwind / Lucide)\n15 Views + Universal Workspace"]
        CLI["CLI (sessionmesh)"]
        MCP["MCP Server (JSON-RPC 2.0 stdio)"]
    end

    subgraph Adapters["Integration & Adapter Layer"]
        WEB["Browser Adapters\nchatgpt-web | claude-web | gemini-web"]
        API_P["Official & Local API Adapters\nOpenAI | Anthropic | Gemini | Ollama | OpenAI-Compat"]
        SDKS["SDKs\nTypeScript | Python | Rust"]
    end

    subgraph Core["Rust Harness Core (127.0.0.1:4180)"]
        HTTP["Axum /api/v1 REST + Authenticated WebSocket"]
        SYNC["Sync Engine & Event Bus\nIdempotency | Logical Clocks | Loop Suppression"]
        COMP["Context Compiler\n7 Policies | Token Budgets | Prompt-Injection Delimiters"]
        SESS["Session, Branching, Checkpoint & Portability Engine"]
        SEC["Security Engine\nXChaCha20-Poly1305 Vault | Argon2id | Redaction | Origin Guard"]
    end

    subgraph Persistence["Local-First Persistence"]
        DB["SQLite WAL + FTS5\n24 Tables + Append-Only Event Store"]
        ART["Content-Addressable Artifact Store (SHA-256 + gzip)"]
        RELAY["Optional Self-Hosted E2EE Relay (Zero-Knowledge)"]
    end

    EXT --> WEB --> HTTP
    DASH --> HTTP
    CLI --> Core
    MCP --> Core
    SDKS --> HTTP
    HTTP --> SEC --> SYNC
    SYNC --> DB
    SESS --> DB
    SESS --> ART
    COMP --> DB
    Core --> API_P
    Core -. "Optional XChaCha20-Poly1305" .-> RELAY
```
