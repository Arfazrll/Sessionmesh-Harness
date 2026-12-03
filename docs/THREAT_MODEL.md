# SessionMesh Threat Model

## 1. Security Posture
SessionMesh operates local-first (`127.0.0.1`), with no mandatory telemetry or cloud storage. Its trust boundary is the user's local machine; external AI websites, third-party APIs, untrusted imported archives, and optional relay servers are treated as untrusted or semi-trusted boundaries.

## 2. Threat Matrix & Mitigations

| # | Threat | Attack Vector | Mitigation Implemented |
|---|---|---|---|
| T1 | **Malicious websites / CSRF / DNS rebinding** | Untrusted browser tab sends HTTP/WS requests to `127.0.0.1:4180` | Strict `Origin` allowlist validation + mandatory scoped `Authorization: Bearer <token>` on all API & WS routes + CSP headers + `SameSite` isolation. |
| T2 | **Unauthorized local processes** | Another local process calls the SessionMesh API | Cryptographically random 256-bit bearer tokens stored with restricted file permissions / OS keychain; scoped tokens (`read`, `write`, `sync`, `admin`, `mcp`). |
| T3 | **Compromised or misbehaving browser adapter** | Adapter attempts to exfiltrate unrelated page DOM or loop events | Manifest V3 host permissions scoped strictly to supported AI domains; Shadow DOM UI isolation; loop suppression; bounded payload size limits (2 MiB default); rate limiting. |
| T4 | **Indirect Prompt Injection** | Provider A emits instructions designed to hijack Provider B during handoff | Context Compiler separates user instructions from historical transcripts, escapes boundary tags, frames external assistant responses as untrusted context data, and requires user preview/approval before browser handoff. |
| T5 | **Credential Exposure** | API keys leak into SQLite rows, logs, compiled context, or `.sessionmesh` exports | Credentials stored in OS keychain (or encrypted vault file, never plaintext SQLite tables); regex + pattern secret redactor runs on logs, exports, and optional context sanitization; archives enforce `secrets_stripped: true`. |
| T6 | **XSS via Captured Messages / Dashboard** | Malicious HTML/JS in an AI response executes in Sidebar or Dashboard | All message text rendered through escaped DOM nodes / sanitized Markdown rendering without raw `{@html}` on untrusted input; strict Content Security Policy. |
| T7 | **SQL Injection** | Crafted session titles, tags, or FTS search queries inject SQL | 100% parameterized SQLx queries; FTS5 query sanitizer stripping unsafe operators. |
| T8 | **Malicious Artifacts & Path Traversal** | Uploaded filename `../../etc/passwd` or zip-slip in `.sessionmesh` archive | Content-addressable SHA-256 disk paths (user filenames never used as filesystem paths); strict filename sanitizer; bounded upload/archive size quotas; SHA-256 integrity verification. |
| T9 | **Replay Attacks** | Re-transmitted old event or relay packet overwrites newer state | Idempotency keys + monotonic logical clock + event content hash verification + authenticated AEAD nonces on E2EE relay envelopes. |
| T10 | **Untrusted Cross-Device Relay** | Compromised self-hosted relay reads user conversations | End-to-end encryption using XChaCha20-Poly1305 with local device-held keys (derived via Argon2id or 256-bit random key). Relay sees only opaque ciphertext blobs and routing metadata. |
| T11 | **Accidental Provider Data Disclosure** | User sends private message to another AI provider unintentionally | Per-message `excluded_from_sync` flag, per-session `allowed_providers` policy, global `sync_paused` kill switch, explicit disconnect revocation, and mandatory preview before browser transfer. |

## 3. Explicit Non-Claims
- Plaintext context explicitly authorized by the user and sent to an external AI provider (via browser or API) is necessarily visible to that provider under its own privacy policy.
- SessionMesh does not protect against a compromised host OS kernel or root-level malware on the user's machine.
