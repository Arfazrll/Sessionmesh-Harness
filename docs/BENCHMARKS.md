# SessionMesh Verified Benchmark Report

## Environment & Workload
- **Date**: 2026-12-03
- **Platform**: Windows (`x86_64-pc-windows-msvc`), Rust `1.99.1`, `--release` profile
- **Command**: `cargo run --release -p sessionmesh-bench`
- **Reference Workload**:
  - 500 sequential USP v1.0.0 `message.created` events persisted in individual ACID SQLite WAL transactions with materialized `messages` projection, `message_versions` history, `sync_cursors` update, and live `tokio::sync::broadcast` fan-out.
  - Full Context Compiler run over all 500 messages (`token_budget = 16384`, target `gemini-api`).
  - 64 KiB artifact SHA-256 hashing, gzip compression, and duplicate write deduplication.
  - Full 500-message `.sessionmesh` archive export (with secret redaction + SHA-256 manifest) and verified import into a clean runtime instance.

## Actual Measured Results

| Metric | Measured Value | Target / Notes |
|---|---|---|
| Cold startup (SQLite WAL + migrations + vault + registry) | **99.63 ms** | Native single-binary startup |
| Sustained event ingestion throughput | **825.4 events/sec** | Individual ACID SQLite WAL transactions |
| Local event propagation **p50** | **0.89 ms** | Persist + live bus delivery |
| Local event propagation **p95** | **1.68 ms** | **Target < 200 ms: PASS** |
| Local event propagation **p99** | **11.99 ms** | Includes occasional WAL checkpoint flush |
| Context Compiler (500 messages, full policy) | **15.52 ms** | Redaction + prompt-injection neutralization |
| SQLite ordered message list (500 messages) | **7.11 ms** | Indexed `(session_id, branch_id, logical_clock, sequence)` |
| Artifact store write (64 KiB + SHA-256 + gzip) | **20.21 ms** | Content-addressable disk write |
| Artifact deduplication hit (64 KiB) | **2.00 ms** | Content hash match (`artifact_hashes_equal: true`) |
| Export 500-message `.sessionmesh` archive | **33.00 ms** | Secrets stripped + SHA-256 integrity hash |
| Import 500-message `.sessionmesh` archive | **644.40 ms** | Full integrity verification + 500-event replay |

## Reproducing
```bash
cargo run --release -p sessionmesh-bench
```
