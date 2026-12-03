# ADR-002: Honest Browser Adapter Boundaries & User-Controlled Handoff

- **Status**: Accepted
- **Date**: 2026-12-03

## Context
Web AI interfaces (`chatgpt.com`, `claude.ai`, `gemini.google.com`) do not expose official browser APIs for injecting messages directly into their native history or reading hidden model state.

## Decision
1. Browser adapters observe only visible rendered DOM transcripts using resilient multi-selector fallback chains and Shadow DOM isolated overlays.
2. Adapters never read authentication cookies, private tokens, or undocumented private backend endpoints.
3. Context transfer prepares a clearly previewed, user-authorized context package into the destination prompt editor and **never auto-submits** by default.
4. Synchronized overlay messages are always labeled as SessionMesh shared context, never disguised as native provider messages.
