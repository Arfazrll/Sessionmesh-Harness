# ADR-003: Effectively-Once Event Ordering & Loop Prevention

- **Status**: Accepted
- **Date**: 2026-12-03

## Context
Multi-tab browser extensions, offline queues, and concurrent API adapters can emit duplicate or out-of-order events, and naive bidirectional sync risks infinite echo loops.

## Decision
1. Every USP event carries `event_id`, `idempotency_key`, `origin_id`, `logical_clock`, `sequence`, and `correlation_id`.
2. Total deterministic ordering uses `(logical_clock, sequence, event_id)` rather than wall-clock timestamps alone.
3. SQLite enforces `UNIQUE(event_id)` and `UNIQUE(session_id, idempotency_key)` inside write transactions.
4. Loop prevention combines `origin_id` filtering, `correlation_id` tracking, and short-lived prepared-context content-hash suppression in browser adapters.
