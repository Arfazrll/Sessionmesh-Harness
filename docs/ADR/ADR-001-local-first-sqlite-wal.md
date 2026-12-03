# ADR-001: Local-First Rust Core with SQLite WAL Event Store

- **Status**: Accepted
- **Date**: 2026-12-03

## Context
SessionMesh must run out of the box on Windows, Linux, and macOS without requiring Docker, PostgreSQL, Redis, or cloud accounts, while delivering durable event sourcing, low latency (<200ms p95 local propagation), and crash resilience.

## Decision
Implement the core harness in Rust (Cargo workspace) using Tokio + Axum + SQLx with SQLite in WAL mode (`journal_mode=WAL`, `synchronous=NORMAL`, `foreign_keys=ON`). Events are appended transactionally alongside materialized projections.

## Consequences
- Zero external database dependencies; single binary `sessionmesh` starts locally.
- Transactional ACID guarantees for event ingestion, deduplication, and projection updates.
- Cross-device synchronization is strictly optional via the E2EE `sessionmesh-relay` crate.
