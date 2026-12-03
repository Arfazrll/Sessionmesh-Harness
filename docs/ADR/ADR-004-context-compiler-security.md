# ADR-004: Prompt-Injection Hardened Context Compilation

- **Status**: Accepted
- **Date**: 2026-12-03

## Context
Transferring assistant responses from Provider A into Provider B introduces indirect prompt-injection risk if historical messages are elevated to system-instruction trust levels.

## Decision
1. The Context Compiler strictly separates user-authorized `shared_instructions` from historical cross-provider messages.
2. Historical messages from external providers are tagged with explicit provenance (`provider_id`, `model_id`, `message_id`) and framed as untrusted contextual transcript data (`<sessionmesh_context_transcript>` delimiters with delimiter-escape sanitization).
3. Messages flagged `excluded_from_sync` or denied by per-session `access_policies` are filtered before compilation and recorded only in excluded counts.
4. Token counts are explicitly differentiated between `estimated_tokens` (local heuristic) and `actual_tokens` (provider-reported).
