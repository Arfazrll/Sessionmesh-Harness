# Provider Capability Matrix

SessionMesh never hides or fabricates unsupported provider capabilities. Every adapter declares its exact capability flags at runtime, negotiated via `POST /api/v1/providers/:id/negotiate`.

| Provider ID | Kind | Transcript Capture | Streaming Capture | Context Prep | Direct API Submit | Native History Mutate | Offline Support | Notes |
|---|---|---|---|---|---|---|---|---|
| `chatgpt-web` | Browser | Yes | Yes | Yes | **No** (user sends) | **No** | Yes (IndexedDB queue) | Shadow DOM overlay + non-submitting editor prep on `chatgpt.com` |
| `claude-web` | Browser | Yes | Yes | Yes | **No** (user sends) | **No** | Yes (IndexedDB queue) | Shadow DOM overlay + non-submitting editor prep on `claude.ai` |
| `gemini-web` | Browser | Yes | Yes | Yes | **No** (user sends) | **No** | Yes (IndexedDB queue) | Shadow DOM overlay + non-submitting editor prep on `gemini.google.com` |
| `copilot-web` | Browser | Yes | Yes | Yes | **No** (user sends) | **No** | Yes (IndexedDB queue) | Shadow DOM overlay + non-submitting editor prep on `copilot.microsoft.com` and `github.com/copilot` |
| `openai-api` | Official API | Yes | Yes (SSE) | Yes | Yes | **No** | No | Official `/v1/chat/completions`; API key stored in encrypted vault |
| `github-models-api` | Official API | Yes | Yes (SSE) | Yes | Yes | **No** | No | Official GitHub Models / Copilot ecosystem inference API (`models.github.ai/inference`); PAT stored in encrypted vault |
| `anthropic-api` | Official API | Yes | Yes (SSE) | Yes | Yes | **No** | No | Official `/v1/messages`; API key stored in encrypted vault |
| `gemini-api` | Official API | Yes | Yes | Yes | Yes | **No** | No | Official Gemini `generateContent` API; API key stored in encrypted vault |
| `ollama` | Local API | Yes | Yes (NDJSON) | Yes | Yes | **No** | **Yes (100% local)** | Connects to local Ollama `/api/chat` (`127.0.0.1:11434`) |
| `openai-compatible` | Local/Remote API | Yes | Yes (SSE) | Yes | Yes | **No** | Yes (when local) | LM Studio, vLLM, OpenRouter, or any `/v1/chat/completions` host |
| `fixture-alpha` / `fixture-beta` | Test Fixture | Yes | Yes | Yes | Yes | **No** | Yes | Explicitly labeled deterministic offline fixtures for automated tests/demos |

## Explicit Non-Capabilities
- **No cookie scraping or private undocumented endpoints**: Browser adapters strictly observe visible rendered DOM transcripts.
- **No hidden reasoning / KV cache extraction**: SessionMesh synchronizes portable, user-visible conversation state only.
- **No automatic browser prompt submission**: Context preparation populates the destination prompt editor after explicit user preview and approval; the user presses Send.
