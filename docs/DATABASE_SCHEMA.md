# SessionMesh Database Schema & ERD

SessionMesh persists all durable state locally in SQLite (`<data_dir>/sessionmesh.db`) configured with:
- `PRAGMA journal_mode = WAL;`
- `PRAGMA synchronous = NORMAL;`
- `PRAGMA foreign_keys = ON;`
- Transactional event append + projection updates in `migrations/0001_initial_schema.sql`.
- Zero plaintext API keys in SQLite (credentials live exclusively in `<data_dir>/secrets/credentials.enc.json` encrypted with XChaCha20-Poly1305).

## Entity-Relationship Diagram

```mermaid
erDiagram
    sessions ||--o{ session_branches : has
    sessions ||--o{ messages : contains
    sessions ||--o{ events : records
    sessions ||--o{ conversation_mappings : maps
    sessions ||--o{ provider_connections : links
    sessions ||--o{ checkpoints : snapshots
    sessions ||--o{ sync_cursors : tracks
    sessions ||--o{ sync_conflicts : logs
    sessions ||--o{ context_snapshots : compiles
    sessions ||--o{ context_transfers : audits
    sessions ||--o{ session_artifacts : attaches
    sessions ||--o{ memory_entries : scopes

    providers ||--|| provider_capabilities : declares
    providers ||--o{ provider_connections : connects
    providers ||--o{ conversation_mappings : identifies

    messages ||--o{ message_versions : versions
    events ||--o{ event_dependencies : causally_links
    artifacts ||--o{ artifact_versions : versions
    artifacts ||--o{ session_artifacts : linked_by
    context_snapshots ||--o{ context_transfers : transferred_via
```

## Full Table Inventory (24 Core Tables + FTS5 Index)
1. `sessions` — Universal session metadata, active branch, logical clock, privacy JSON.
2. `session_branches` — Non-destructive Git-inspired conversation branches (`parent_branch_id`, `fork_message_id`, `head_message_id`).
3. `providers` — Registered browser, official API, local API, and test fixture providers.
4. `provider_capabilities` — Explicit 15-capability matrix JSON per provider.
5. `provider_connections` — Live per-session provider connection & heartbeat state.
6. `conversation_mappings` — Strict separation mapping `(provider_id, native_conversation_id) -> (session_id, branch_id)`.
7. `messages` — Materialized, deterministically ordered universal messages with `excluded_from_sync` privacy flag and actual vs estimated token separation.
8. `message_versions` — Immutable edit/regeneration history per message.
9. `events` — Append-only USP v1.0.0 event log with `UNIQUE(event_id)` and `UNIQUE(session_id, idempotency_key)`.
10. `event_dependencies` — Causal DAG parent links (`parent_event_id`).
11. `sync_cursors` — Per-origin replay cursors (`last_seq_pk`, `last_logical_clock`, retry & error tracking).
12. `sync_conflicts` — Open/resolved branch or concurrent edit conflicts.
13. `checkpoints` — SessionMesh-managed local revision snapshots.
14. `artifacts` — Content-addressable SHA-256 artifact registry.
15. `artifact_versions` — Artifact version history.
16. `session_artifacts` — Many-to-many session-to-artifact associations.
17. `memory_entries` + `memory_entries_fts` (FTS5 virtual table with insert/update/delete triggers).
18. `context_snapshots` — Persisted compiled context packages with revision hash and included/excluded message IDs.
19. `context_transfers` — Audited cross-provider handoff transfers with explicit `authorized_by_user`.
20. `registered_devices` — Registered devices and scoped token hashes for optional cross-device sync.
21. `access_policies` — Per-resource read/write/sync/export access controls.
22. `audit_logs` — Structured, secret-redacted security audit trail.
23. `application_settings` — Persisted local runtime preferences.
24. `migration_metadata` — Versioned schema migration checksums.
