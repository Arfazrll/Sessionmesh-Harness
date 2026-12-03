-- SessionMesh SQLite Schema v1 (WAL Mode, Foreign Keys Enforced)
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS migration_metadata (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    checksum TEXT NOT NULL,
    applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    session_id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    active_branch_id TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived', 'deleted')),
    shared_instructions TEXT NOT NULL DEFAULT '',
    tags_json TEXT NOT NULL DEFAULT '[]',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    privacy_json TEXT NOT NULL DEFAULT '{}',
    version INTEGER NOT NULL DEFAULT 1,
    logical_clock INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sessions_status_updated ON sessions(status, updated_at DESC);

CREATE TABLE IF NOT EXISTS session_branches (
    branch_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    parent_branch_id TEXT REFERENCES session_branches(branch_id) ON DELETE SET NULL,
    fork_message_id TEXT,
    head_message_id TEXT,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'merged', 'archived')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_branches_session ON session_branches(session_id);

CREATE TABLE IF NOT EXISTS providers (
    provider_id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('browser', 'official_api', 'local_api', 'fixture')),
    enabled INTEGER NOT NULL DEFAULT 1,
    base_url TEXT,
    default_model TEXT,
    models_json TEXT NOT NULL DEFAULT '[]',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS provider_capabilities (
    provider_id TEXT PRIMARY KEY REFERENCES providers(provider_id) ON DELETE CASCADE,
    capabilities_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS provider_connections (
    connection_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
    branch_id TEXT NOT NULL REFERENCES session_branches(branch_id) ON DELETE CASCADE,
    provider_id TEXT NOT NULL REFERENCES providers(provider_id) ON DELETE CASCADE,
    origin_id TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('connected', 'disconnected', 'degraded', 'paused')),
    last_heartbeat_at TEXT NOT NULL,
    health_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(session_id, provider_id, origin_id)
);

CREATE INDEX IF NOT EXISTS idx_provider_connections_session ON provider_connections(session_id, status);

CREATE TABLE IF NOT EXISTS conversation_mappings (
    mapping_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
    branch_id TEXT NOT NULL REFERENCES session_branches(branch_id) ON DELETE CASCADE,
    provider_id TEXT NOT NULL REFERENCES providers(provider_id) ON DELETE CASCADE,
    native_conversation_id TEXT NOT NULL,
    native_url TEXT,
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(provider_id, native_conversation_id)
);

CREATE INDEX IF NOT EXISTS idx_mappings_session ON conversation_mappings(session_id);

CREATE TABLE IF NOT EXISTS messages (
    message_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
    branch_id TEXT NOT NULL REFERENCES session_branches(branch_id) ON DELETE CASCADE,
    parent_message_id TEXT REFERENCES messages(message_id) ON DELETE SET NULL,
    role TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'system_instruction', 'tool_call', 'tool_result')),
    provider_id TEXT NOT NULL,
    model_id TEXT,
    origin_id TEXT NOT NULL,
    native_conversation_id TEXT,
    native_message_id TEXT,
    blocks_json TEXT NOT NULL,
    plain_text TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    logical_clock INTEGER NOT NULL,
    sequence INTEGER NOT NULL,
    excluded_from_sync INTEGER NOT NULL DEFAULT 0,
    deleted INTEGER NOT NULL DEFAULT 0,
    version INTEGER NOT NULL DEFAULT 1,
    actual_input_tokens INTEGER,
    actual_output_tokens INTEGER,
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_messages_session_branch_order
    ON messages(session_id, branch_id, logical_clock ASC, sequence ASC, message_id ASC);
CREATE INDEX IF NOT EXISTS idx_messages_native
    ON messages(provider_id, native_conversation_id, native_message_id);

CREATE TABLE IF NOT EXISTS message_versions (
    version_id TEXT PRIMARY KEY,
    message_id TEXT NOT NULL REFERENCES messages(message_id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    blocks_json TEXT NOT NULL,
    plain_text TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    reason TEXT NOT NULL DEFAULT 'edit',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_message_versions_msg ON message_versions(message_id, version DESC);

CREATE TABLE IF NOT EXISTS events (
    seq_pk INTEGER PRIMARY KEY AUTOINCREMENT,
    event_id TEXT NOT NULL UNIQUE,
    protocol_version TEXT NOT NULL,
    session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
    branch_id TEXT NOT NULL,
    origin_id TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    native_conversation_id TEXT,
    native_message_id TEXT,
    event_type TEXT NOT NULL,
    logical_clock INTEGER NOT NULL,
    sequence INTEGER NOT NULL,
    parent_event_ids_json TEXT NOT NULL DEFAULT '[]',
    correlation_id TEXT,
    idempotency_key TEXT NOT NULL,
    timestamp TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    schema_version INTEGER NOT NULL DEFAULT 1,
    delivery_status TEXT NOT NULL DEFAULT 'persisted',
    acknowledged_at TEXT,
    latency_ms INTEGER,
    UNIQUE(session_id, idempotency_key)
);

CREATE INDEX IF NOT EXISTS idx_events_session_order
    ON events(session_id, logical_clock ASC, sequence ASC, event_id ASC);
CREATE INDEX IF NOT EXISTS idx_events_seq_pk ON events(session_id, seq_pk ASC);
CREATE INDEX IF NOT EXISTS idx_events_type ON events(event_type);

CREATE TABLE IF NOT EXISTS event_dependencies (
    event_id TEXT NOT NULL REFERENCES events(event_id) ON DELETE CASCADE,
    parent_event_id TEXT NOT NULL,
    PRIMARY KEY (event_id, parent_event_id)
);

CREATE TABLE IF NOT EXISTS sync_cursors (
    cursor_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
    origin_id TEXT NOT NULL,
    last_seq_pk INTEGER NOT NULL DEFAULT 0,
    last_logical_clock INTEGER NOT NULL DEFAULT 0,
    last_event_id TEXT,
    pending_count INTEGER NOT NULL DEFAULT 0,
    retry_count INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    updated_at TEXT NOT NULL,
    UNIQUE(session_id, origin_id)
);

CREATE TABLE IF NOT EXISTS sync_conflicts (
    conflict_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
    branch_id TEXT NOT NULL,
    event_a_id TEXT NOT NULL,
    event_b_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'resolved', 'dismissed')),
    resolution_json TEXT,
    created_at TEXT NOT NULL,
    resolved_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_sync_conflicts_session ON sync_conflicts(session_id, status);

CREATE TABLE IF NOT EXISTS checkpoints (
    checkpoint_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
    branch_id TEXT NOT NULL REFERENCES session_branches(branch_id) ON DELETE CASCADE,
    label TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    event_seq_pk INTEGER NOT NULL,
    logical_clock INTEGER NOT NULL,
    head_message_id TEXT,
    snapshot_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_checkpoints_session ON checkpoints(session_id, created_at DESC);

CREATE TABLE IF NOT EXISTS artifacts (
    artifact_id TEXT PRIMARY KEY,
    filename TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    compressed INTEGER NOT NULL DEFAULT 0,
    source_provider TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    access_policy_json TEXT NOT NULL DEFAULT '{}',
    storage_rel_path TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_artifacts_hash ON artifacts(content_hash);

CREATE TABLE IF NOT EXISTS artifact_versions (
    artifact_version_id TEXT PRIMARY KEY,
    artifact_id TEXT NOT NULL REFERENCES artifacts(artifact_id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    content_hash TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    storage_rel_path TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS session_artifacts (
    session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
    artifact_id TEXT NOT NULL REFERENCES artifacts(artifact_id) ON DELETE CASCADE,
    attached_at TEXT NOT NULL,
    PRIMARY KEY (session_id, artifact_id)
);

CREATE TABLE IF NOT EXISTS memory_entries (
    memory_id TEXT PRIMARY KEY,
    session_id TEXT REFERENCES sessions(session_id) ON DELETE CASCADE,
    project_key TEXT,
    scope TEXT NOT NULL CHECK (scope IN ('session', 'project', 'user', 'working')),
    category TEXT NOT NULL DEFAULT 'fact' CHECK (category IN ('preference', 'requirement', 'decision', 'constraint', 'specification', 'fact')),
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    source TEXT NOT NULL,
    privacy_level TEXT NOT NULL DEFAULT 'shared' CHECK (privacy_level IN ('shared', 'local_only', 'restricted')),
    enabled INTEGER NOT NULL DEFAULT 1,
    version INTEGER NOT NULL DEFAULT 1,
    expires_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_memory_scope_session ON memory_entries(scope, session_id, enabled);

CREATE VIRTUAL TABLE IF NOT EXISTS memory_entries_fts USING fts5(
    memory_id UNINDEXED,
    title,
    content,
    category,
    content='memory_entries',
    content_rowid='rowid'
);

CREATE TRIGGER IF NOT EXISTS memory_entries_ai AFTER INSERT ON memory_entries BEGIN
    INSERT INTO memory_entries_fts(rowid, memory_id, title, content, category)
    VALUES (new.rowid, new.memory_id, new.title, new.content, new.category);
END;

CREATE TRIGGER IF NOT EXISTS memory_entries_ad AFTER DELETE ON memory_entries BEGIN
    INSERT INTO memory_entries_fts(memory_entries_fts, rowid, memory_id, title, content, category)
    VALUES ('delete', old.rowid, old.memory_id, old.title, old.content, old.category);
END;

CREATE TRIGGER IF NOT EXISTS memory_entries_au AFTER UPDATE ON memory_entries BEGIN
    INSERT INTO memory_entries_fts(memory_entries_fts, rowid, memory_id, title, content, category)
    VALUES ('delete', old.rowid, old.memory_id, old.title, old.content, old.category);
    INSERT INTO memory_entries_fts(rowid, memory_id, title, content, category)
    VALUES (new.rowid, new.memory_id, new.title, new.content, new.category);
END;

CREATE TABLE IF NOT EXISTS context_snapshots (
    snapshot_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
    branch_id TEXT NOT NULL,
    target_provider TEXT NOT NULL,
    policy TEXT NOT NULL,
    revision_hash TEXT NOT NULL,
    estimated_tokens INTEGER NOT NULL,
    actual_tokens INTEGER,
    included_message_ids_json TEXT NOT NULL,
    excluded_message_ids_json TEXT NOT NULL,
    compiled_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_context_snapshots_session ON context_snapshots(session_id, created_at DESC);

CREATE TABLE IF NOT EXISTS context_transfers (
    transfer_id TEXT PRIMARY KEY,
    snapshot_id TEXT NOT NULL REFERENCES context_snapshots(snapshot_id) ON DELETE CASCADE,
    session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
    source_provider TEXT NOT NULL,
    destination_provider TEXT NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('manual', 'assisted', 'auto_prepare', 'official_api')),
    status TEXT NOT NULL CHECK (status IN ('previewed', 'authorized', 'applied', 'failed', 'cancelled')),
    authorized_by_user INTEGER NOT NULL DEFAULT 0,
    error_message TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_context_transfers_session ON context_transfers(session_id, created_at DESC);

CREATE TABLE IF NOT EXISTS registered_devices (
    device_id TEXT PRIMARY KEY,
    device_name TEXT NOT NULL,
    public_key_b64 TEXT NOT NULL,
    token_hash TEXT NOT NULL,
    scopes_json TEXT NOT NULL,
    revoked INTEGER NOT NULL DEFAULT 0,
    last_seen_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS access_policies (
    policy_id TEXT PRIMARY KEY,
    resource_type TEXT NOT NULL CHECK (resource_type IN ('session', 'artifact', 'memory', 'provider', 'mcp')),
    resource_id TEXT NOT NULL,
    provider_id TEXT,
    allow_read INTEGER NOT NULL DEFAULT 1,
    allow_write INTEGER NOT NULL DEFAULT 1,
    allow_sync INTEGER NOT NULL DEFAULT 1,
    allow_export INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL,
    UNIQUE(resource_type, resource_id, provider_id)
);

CREATE TABLE IF NOT EXISTS audit_logs (
    audit_id TEXT PRIMARY KEY,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    resource_type TEXT NOT NULL,
    resource_id TEXT,
    outcome TEXT NOT NULL CHECK (outcome IN ('allowed', 'denied', 'error')),
    details_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_created ON audit_logs(created_at DESC);

CREATE TABLE IF NOT EXISTS application_settings (
    setting_key TEXT PRIMARY KEY,
    setting_value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

INSERT OR IGNORE INTO migration_metadata (version, name, checksum, applied_at)
VALUES (1, '0001_initial_schema', 'usp-v1-initial-schema', datetime('now'));
