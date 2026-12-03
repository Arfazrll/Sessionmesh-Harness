use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sessionmesh_protocol::{
    blocks_to_plain_text, compute_sha256_hex, ArtifactRecord, AuditLogEntry, CheckpointRecord,
    CompiledContext, ContentBlock, ContextTransfer, ConversationMapping, EventEnvelope, EventType,
    IngestResult, MemoryEntry, Message, MessageRole, ProviderCapabilities, ProviderConnection,
    ProviderDescriptor, ProviderKind, Session, SessionBranch, SessionPrivacySettings, SyncConflict,
    SyncCursor,
};
use sessionmesh_security::redact_json_value;
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    Row, SqlitePool,
};
use std::path::Path;
use std::str::FromStr;
use std::time::Instant;
use thiserror::Error;
use uuid::Uuid;

const INITIAL_SCHEMA_SQL: &str = include_str!("../../../migrations/0001_initial_schema.sql");

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("protocol error: {0}")]
    Protocol(#[from] sessionmesh_protocol::ProtocolError),
    #[error("entity not found: {0}")]
    NotFound(String),
    #[error("invalid state: {0}")]
    InvalidState(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageStats {
    pub active_sessions: i64,
    pub total_messages: i64,
    pub total_events: i64,
    pub total_artifacts: i64,
    pub total_memory_entries: i64,
    pub total_context_transfers: i64,
    pub open_conflicts: i64,
    pub db_size_bytes: u64,
    pub integrity_ok: bool,
}

#[derive(Debug, Clone)]
pub struct Storage {
    pool: SqlitePool,
    db_path: Option<std::path::PathBuf>,
}

impl Storage {
    pub async fn open_path(db_path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                StorageError::InvalidState(format!("failed to create db directory: {e}"))
            })?;
        }
        let url = format!(
            "sqlite://{}?mode=rwc",
            db_path.to_string_lossy().replace('\\', "/")
        );
        let opts = SqliteConnectOptions::from_str(&url)?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(std::time::Duration::from_secs(10));

        let pool = SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(opts)
            .await?;

        let storage = Self {
            pool,
            db_path: Some(db_path.to_path_buf()),
        };
        storage.run_migrations().await?;
        Ok(storage)
    }

    pub async fn open_in_memory() -> Result<Self, StorageError> {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")?
            .foreign_keys(true)
            .busy_timeout(std::time::Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await?;
        let storage = Self {
            pool,
            db_path: None,
        };
        storage.run_migrations().await?;
        Ok(storage)
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub async fn run_migrations(&self) -> Result<(), StorageError> {
        sqlx::raw_sql(INITIAL_SCHEMA_SQL)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn integrity_check(&self) -> Result<bool, StorageError> {
        let row = sqlx::query("PRAGMA integrity_check")
            .fetch_one(&self.pool)
            .await?;
        let res: String = row.try_get(0)?;
        Ok(res.eq_ignore_ascii_case("ok"))
    }

    pub async fn stats(&self) -> Result<StorageStats, StorageError> {
        let active_sessions: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM sessions WHERE status = 'active'")
                .fetch_one(&self.pool)
                .await?;
        let total_messages: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM messages WHERE deleted = 0")
                .fetch_one(&self.pool)
                .await?;
        let total_events: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events")
            .fetch_one(&self.pool)
            .await?;
        let total_artifacts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM artifacts")
            .fetch_one(&self.pool)
            .await?;
        let total_memory_entries: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM memory_entries")
            .fetch_one(&self.pool)
            .await?;
        let total_context_transfers: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM context_transfers")
                .fetch_one(&self.pool)
                .await?;
        let open_conflicts: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM sync_conflicts WHERE status = 'open'")
                .fetch_one(&self.pool)
                .await?;
        let db_size_bytes = self
            .db_path
            .as_ref()
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| m.len())
            .unwrap_or(0);
        let integrity_ok = self.integrity_check().await.unwrap_or(false);

        Ok(StorageStats {
            active_sessions,
            total_messages,
            total_events,
            total_artifacts,
            total_memory_entries,
            total_context_transfers,
            open_conflicts,
            db_size_bytes,
            integrity_ok,
        })
    }

    // ---- Providers ----

    pub async fn upsert_provider(&self, desc: &ProviderDescriptor) -> Result<(), StorageError> {
        let now = Utc::now().to_rfc3339();
        let models_json = serde_json::to_string(&desc.models)?;
        let meta_json = serde_json::to_string(&serde_json::json!({
            "configured": desc.configured,
            "notes": desc.notes
        }))?;
        let caps_json = serde_json::to_string(&desc.capabilities)?;

        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO providers (provider_id, display_name, kind, enabled, base_url, default_model, models_json, metadata_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(provider_id) DO UPDATE SET
               display_name = excluded.display_name,
               kind = excluded.kind,
               enabled = excluded.enabled,
               base_url = excluded.base_url,
               default_model = excluded.default_model,
               models_json = excluded.models_json,
               metadata_json = excluded.metadata_json,
               updated_at = excluded.updated_at",
        )
        .bind(&desc.provider_id)
        .bind(&desc.display_name)
        .bind(desc.kind.as_str())
        .bind(if desc.enabled { 1i64 } else { 0i64 })
        .bind(&desc.base_url)
        .bind(&desc.default_model)
        .bind(&models_json)
        .bind(&meta_json)
        .bind(&now)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO provider_capabilities (provider_id, capabilities_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(provider_id) DO UPDATE SET
               capabilities_json = excluded.capabilities_json,
               updated_at = excluded.updated_at",
        )
        .bind(&desc.provider_id)
        .bind(&caps_json)
        .bind(&now)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    pub async fn list_providers(&self) -> Result<Vec<ProviderDescriptor>, StorageError> {
        let rows = sqlx::query(
            "SELECT p.provider_id, p.display_name, p.kind, p.enabled, p.base_url, p.default_model, p.models_json, p.metadata_json, c.capabilities_json
             FROM providers p
             LEFT JOIN provider_capabilities c ON p.provider_id = c.provider_id
             ORDER BY p.provider_id ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let kind_str: String = row.try_get("kind")?;
            let kind = match kind_str.as_str() {
                "browser" => ProviderKind::Browser,
                "official_api" => ProviderKind::OfficialApi,
                "local_api" => ProviderKind::LocalApi,
                _ => ProviderKind::Fixture,
            };
            let models_json: String = row.try_get("models_json")?;
            let meta_json: String = row.try_get("metadata_json")?;
            let caps_json: Option<String> = row.try_get("capabilities_json")?;
            let meta: serde_json::Value = serde_json::from_str(&meta_json).unwrap_or_default();
            let capabilities: ProviderCapabilities = caps_json
                .and_then(|j| serde_json::from_str(&j).ok())
                .unwrap_or_default();

            out.push(ProviderDescriptor {
                provider_id: row.try_get("provider_id")?,
                display_name: row.try_get("display_name")?,
                kind,
                enabled: row.try_get::<i64, _>("enabled")? != 0,
                configured: meta
                    .get("configured")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                base_url: row.try_get("base_url")?,
                default_model: row.try_get("default_model")?,
                models: serde_json::from_str(&models_json).unwrap_or_default(),
                capabilities,
                notes: meta
                    .get("notes")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            });
        }
        Ok(out)
    }

    // ---- Sessions & Branches ----

    pub async fn create_session(
        &self,
        title: &str,
        description: &str,
        shared_instructions: &str,
        tags: &[String],
        privacy: Option<SessionPrivacySettings>,
    ) -> Result<(Session, SessionBranch), StorageError> {
        let session_id = Uuid::now_v7();
        let branch_id = Uuid::now_v7();
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let privacy = privacy.unwrap_or_default();
        let tags_json = serde_json::to_string(tags)?;
        let privacy_json = serde_json::to_string(&privacy)?;

        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO sessions (session_id, title, description, active_branch_id, status, shared_instructions, tags_json, metadata_json, privacy_json, version, logical_clock, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?6, '{}', ?7, 1, 1, ?8, ?8)",
        )
        .bind(session_id.to_string())
        .bind(title)
        .bind(description)
        .bind(branch_id.to_string())
        .bind(shared_instructions)
        .bind(&tags_json)
        .bind(&privacy_json)
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO session_branches (branch_id, session_id, name, parent_branch_id, fork_message_id, head_message_id, status, created_at, updated_at)
             VALUES (?1, ?2, 'main', NULL, NULL, NULL, 'active', ?3, ?3)",
        )
        .bind(branch_id.to_string())
        .bind(session_id.to_string())
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        let ev = EventEnvelope::new(
            session_id,
            branch_id,
            "core:session-manager",
            "sessionmesh",
            EventType::SessionCreated,
            1,
            1,
            format!("session.created:{session_id}"),
            serde_json::json!({
                "title": title,
                "branch_id": branch_id,
            }),
        );
        insert_event_tx(&mut tx, &ev, Some(0)).await?;
        tx.commit().await?;

        let session = Session {
            session_id,
            title: title.to_string(),
            description: description.to_string(),
            active_branch_id: branch_id,
            status: "active".to_string(),
            shared_instructions: shared_instructions.to_string(),
            tags: tags.to_vec(),
            metadata: serde_json::json!({}),
            privacy,
            version: 1,
            logical_clock: 1,
            created_at: now,
            updated_at: now,
        };
        let branch = SessionBranch {
            branch_id,
            session_id,
            name: "main".to_string(),
            parent_branch_id: None,
            fork_message_id: None,
            head_message_id: None,
            status: "active".to_string(),
            created_at: now,
            updated_at: now,
        };
        Ok((session, branch))
    }

    pub async fn get_session(&self, session_id: Uuid) -> Result<Session, StorageError> {
        let row = sqlx::query(
            "SELECT session_id, title, description, active_branch_id, status, shared_instructions, tags_json, metadata_json, privacy_json, version, logical_clock, created_at, updated_at
             FROM sessions WHERE session_id = ?1",
        )
        .bind(session_id.to_string())
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(format!("session {session_id}")))?;
        row_to_session(&row)
    }

    pub async fn list_sessions(
        &self,
        status_filter: Option<&str>,
        query_filter: Option<&str>,
    ) -> Result<Vec<Session>, StorageError> {
        let rows = match (status_filter, query_filter) {
            (Some(status), Some(q)) if !q.trim().is_empty() => {
                let pat = format!("%{}%", q.trim());
                sqlx::query(
                    "SELECT session_id, title, description, active_branch_id, status, shared_instructions, tags_json, metadata_json, privacy_json, version, logical_clock, created_at, updated_at
                     FROM sessions
                     WHERE status = ?1 AND (title LIKE ?2 OR description LIKE ?2 OR tags_json LIKE ?2)
                     ORDER BY updated_at DESC",
                )
                .bind(status)
                .bind(&pat)
                .fetch_all(&self.pool)
                .await?
            }
            (Some(status), _) => {
                sqlx::query(
                    "SELECT session_id, title, description, active_branch_id, status, shared_instructions, tags_json, metadata_json, privacy_json, version, logical_clock, created_at, updated_at
                     FROM sessions WHERE status = ?1 ORDER BY updated_at DESC",
                )
                .bind(status)
                .fetch_all(&self.pool)
                .await?
            }
            (None, Some(q)) if !q.trim().is_empty() => {
                let pat = format!("%{}%", q.trim());
                sqlx::query(
                    "SELECT session_id, title, description, active_branch_id, status, shared_instructions, tags_json, metadata_json, privacy_json, version, logical_clock, created_at, updated_at
                     FROM sessions
                     WHERE status != 'deleted' AND (title LIKE ?1 OR description LIKE ?1 OR tags_json LIKE ?1)
                     ORDER BY updated_at DESC",
                )
                .bind(&pat)
                .fetch_all(&self.pool)
                .await?
            }
            _ => {
                sqlx::query(
                    "SELECT session_id, title, description, active_branch_id, status, shared_instructions, tags_json, metadata_json, privacy_json, version, logical_clock, created_at, updated_at
                     FROM sessions WHERE status != 'deleted' ORDER BY updated_at DESC",
                )
                .fetch_all(&self.pool)
                .await?
            }
        };
        rows.iter().map(row_to_session).collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_session(
        &self,
        session_id: Uuid,
        title: Option<&str>,
        description: Option<&str>,
        shared_instructions: Option<&str>,
        tags: Option<&[String]>,
        status: Option<&str>,
        privacy: Option<&SessionPrivacySettings>,
        active_branch_id: Option<Uuid>,
    ) -> Result<Session, StorageError> {
        let mut s = self.get_session(session_id).await?;
        if let Some(t) = title {
            s.title = t.to_string();
        }
        if let Some(d) = description {
            s.description = d.to_string();
        }
        if let Some(i) = shared_instructions {
            s.shared_instructions = i.to_string();
        }
        if let Some(tg) = tags {
            s.tags = tg.to_vec();
        }
        if let Some(st) = status {
            s.status = st.to_string();
        }
        if let Some(p) = privacy {
            s.privacy = p.clone();
        }
        if let Some(b) = active_branch_id {
            s.active_branch_id = b;
        }
        s.version += 1;
        s.logical_clock += 1;
        s.updated_at = Utc::now();

        sqlx::query(
            "UPDATE sessions SET title=?1, description=?2, active_branch_id=?3, status=?4, shared_instructions=?5, tags_json=?6, privacy_json=?7, version=?8, logical_clock=?9, updated_at=?10
             WHERE session_id=?11",
        )
        .bind(&s.title)
        .bind(&s.description)
        .bind(s.active_branch_id.to_string())
        .bind(&s.status)
        .bind(&s.shared_instructions)
        .bind(serde_json::to_string(&s.tags)?)
        .bind(serde_json::to_string(&s.privacy)?)
        .bind(s.version as i64)
        .bind(s.logical_clock as i64)
        .bind(s.updated_at.to_rfc3339())
        .bind(session_id.to_string())
        .execute(&self.pool)
        .await?;

        Ok(s)
    }

    pub async fn delete_session(&self, session_id: Uuid) -> Result<(), StorageError> {
        let res = sqlx::query("DELETE FROM sessions WHERE session_id = ?1")
            .bind(session_id.to_string())
            .execute(&self.pool)
            .await?;
        if res.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("session {session_id}")));
        }
        Ok(())
    }

    // ---- Branches ----

    pub async fn list_branches(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<SessionBranch>, StorageError> {
        let rows = sqlx::query(
            "SELECT branch_id, session_id, name, parent_branch_id, fork_message_id, head_message_id, status, created_at, updated_at
             FROM session_branches WHERE session_id = ?1 ORDER BY created_at ASC",
        )
        .bind(session_id.to_string())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_branch).collect()
    }

    pub async fn create_branch(
        &self,
        session_id: Uuid,
        name: &str,
        parent_branch_id: Uuid,
        fork_message_id: Option<Uuid>,
    ) -> Result<SessionBranch, StorageError> {
        let branch_id = Uuid::now_v7();
        let now = Utc::now();
        let now_str = now.to_rfc3339();

        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO session_branches (branch_id, session_id, name, parent_branch_id, fork_message_id, head_message_id, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, 'active', ?6, ?6)",
        )
        .bind(branch_id.to_string())
        .bind(session_id.to_string())
        .bind(name)
        .bind(parent_branch_id.to_string())
        .bind(fork_message_id.map(|u| u.to_string()))
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        // Copy ancestor messages up to fork_message_id into the new branch non-destructively
        let parent_msgs = self
            .list_messages(session_id, Some(parent_branch_id), true)
            .await?;
        let mut last_copied_id: Option<Uuid> = None;
        for msg in parent_msgs {
            let new_msg_id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO messages (message_id, session_id, branch_id, parent_message_id, role, provider_id, model_id, origin_id, native_conversation_id, native_message_id, blocks_json, plain_text, content_hash, logical_clock, sequence, excluded_from_sync, deleted, version, actual_input_tokens, actual_output_tokens, metadata_json, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)",
            )
            .bind(new_msg_id.to_string())
            .bind(session_id.to_string())
            .bind(branch_id.to_string())
            .bind(last_copied_id.map(|u| u.to_string()))
            .bind(msg.role.as_str())
            .bind(&msg.provider_id)
            .bind(&msg.model_id)
            .bind(&msg.origin_id)
            .bind(&msg.native_conversation_id)
            .bind(&msg.native_message_id)
            .bind(serde_json::to_string(&msg.blocks)?)
            .bind(&msg.plain_text)
            .bind(&msg.content_hash)
            .bind(msg.logical_clock as i64)
            .bind(msg.sequence as i64)
            .bind(if msg.excluded_from_sync { 1i64 } else { 0i64 })
            .bind(if msg.deleted { 1i64 } else { 0i64 })
            .bind(msg.version as i64)
            .bind(msg.actual_input_tokens.map(|v| v as i64))
            .bind(msg.actual_output_tokens.map(|v| v as i64))
            .bind(serde_json::to_string(&serde_json::json!({
                "copied_from_message_id": msg.message_id,
                "copied_from_branch_id": parent_branch_id
            }))?)
            .bind(msg.created_at.to_rfc3339())
            .bind(&now_str)
            .execute(&mut *tx)
            .await?;

            last_copied_id = Some(new_msg_id);
            if fork_message_id == Some(msg.message_id) {
                break;
            }
        }

        if let Some(head) = last_copied_id {
            sqlx::query("UPDATE session_branches SET head_message_id = ?1 WHERE branch_id = ?2")
                .bind(head.to_string())
                .bind(branch_id.to_string())
                .execute(&mut *tx)
                .await?;
        }

        tx.commit().await?;
        Ok(SessionBranch {
            branch_id,
            session_id,
            name: name.to_string(),
            parent_branch_id: Some(parent_branch_id),
            fork_message_id,
            head_message_id: last_copied_id,
            status: "active".to_string(),
            created_at: now,
            updated_at: now,
        })
    }

    // ---- Conversation Mappings & Connections ----

    pub async fn connect_provider(
        &self,
        session_id: Uuid,
        branch_id: Uuid,
        provider_id: &str,
        origin_id: &str,
        native_conversation_id: Option<&str>,
        native_url: Option<&str>,
    ) -> Result<(ProviderConnection, Option<ConversationMapping>), StorageError> {
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let conn_id = Uuid::now_v7();

        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO provider_connections (connection_id, session_id, branch_id, provider_id, origin_id, status, last_heartbeat_at, health_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'connected', ?6, '{\"ok\":true}', ?6, ?6)
             ON CONFLICT(session_id, provider_id, origin_id) DO UPDATE SET
               branch_id = excluded.branch_id,
               status = 'connected',
               last_heartbeat_at = excluded.last_heartbeat_at,
               updated_at = excluded.updated_at",
        )
        .bind(conn_id.to_string())
        .bind(session_id.to_string())
        .bind(branch_id.to_string())
        .bind(provider_id)
        .bind(origin_id)
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        let mapping = if let Some(native_id) = native_conversation_id {
            let map_id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO conversation_mappings (mapping_id, session_id, branch_id, provider_id, native_conversation_id, native_url, active, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7)
                 ON CONFLICT(provider_id, native_conversation_id) DO UPDATE SET
                   session_id = excluded.session_id,
                   branch_id = excluded.branch_id,
                   native_url = COALESCE(excluded.native_url, conversation_mappings.native_url),
                   active = 1,
                   updated_at = excluded.updated_at",
            )
            .bind(map_id.to_string())
            .bind(session_id.to_string())
            .bind(branch_id.to_string())
            .bind(provider_id)
            .bind(native_id)
            .bind(native_url)
            .bind(&now_str)
            .execute(&mut *tx)
            .await?;

            Some(ConversationMapping {
                mapping_id: map_id,
                session_id,
                branch_id,
                provider_id: provider_id.to_string(),
                native_conversation_id: native_id.to_string(),
                native_url: native_url.map(str::to_string),
                active: true,
                created_at: now,
                updated_at: now,
            })
        } else {
            None
        };

        tx.commit().await?;

        let conn = ProviderConnection {
            connection_id: conn_id,
            session_id,
            branch_id,
            provider_id: provider_id.to_string(),
            origin_id: origin_id.to_string(),
            status: "connected".to_string(),
            last_heartbeat_at: now,
            health: serde_json::json!({"ok": true}),
        };
        Ok((conn, mapping))
    }

    pub async fn disconnect_provider(
        &self,
        session_id: Uuid,
        provider_id: &str,
        origin_id: Option<&str>,
    ) -> Result<(), StorageError> {
        let now_str = Utc::now().to_rfc3339();
        let mut tx = self.pool.begin().await?;
        if let Some(oid) = origin_id {
            sqlx::query(
                "UPDATE provider_connections SET status = 'disconnected', updated_at = ?1
                 WHERE session_id = ?2 AND provider_id = ?3 AND origin_id = ?4",
            )
            .bind(&now_str)
            .bind(session_id.to_string())
            .bind(provider_id)
            .bind(oid)
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query(
                "UPDATE provider_connections SET status = 'disconnected', updated_at = ?1
                 WHERE session_id = ?2 AND provider_id = ?3",
            )
            .bind(&now_str)
            .bind(session_id.to_string())
            .bind(provider_id)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(
            "UPDATE conversation_mappings SET active = 0, updated_at = ?1
             WHERE session_id = ?2 AND provider_id = ?3",
        )
        .bind(&now_str)
        .bind(session_id.to_string())
        .bind(provider_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn is_provider_connected(
        &self,
        session_id: Uuid,
        provider_id: &str,
    ) -> Result<bool, StorageError> {
        // Check if there is an explicit disconnected state with no active connection
        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM provider_connections WHERE session_id = ?1 AND provider_id = ?2",
        )
        .bind(session_id.to_string())
        .bind(provider_id)
        .fetch_one(&self.pool)
        .await?;
        if total == 0 {
            return Ok(true); // Not explicitly registered/disconnected yet
        }
        let connected: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM provider_connections WHERE session_id = ?1 AND provider_id = ?2 AND status = 'connected'",
        )
        .bind(session_id.to_string())
        .bind(provider_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(connected > 0)
    }

    pub async fn list_connections(
        &self,
        session_id: Option<Uuid>,
    ) -> Result<Vec<ProviderConnection>, StorageError> {
        let rows = if let Some(sid) = session_id {
            sqlx::query(
                "SELECT connection_id, session_id, branch_id, provider_id, origin_id, status, last_heartbeat_at, health_json
                 FROM provider_connections WHERE session_id = ?1 ORDER BY updated_at DESC",
            )
            .bind(sid.to_string())
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query(
                "SELECT connection_id, session_id, branch_id, provider_id, origin_id, status, last_heartbeat_at, health_json
                 FROM provider_connections ORDER BY updated_at DESC",
            )
            .fetch_all(&self.pool)
            .await?
        };
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(ProviderConnection {
                connection_id: parse_uuid(&row.try_get::<String, _>("connection_id")?)?,
                session_id: parse_uuid(&row.try_get::<String, _>("session_id")?)?,
                branch_id: parse_uuid(&row.try_get::<String, _>("branch_id")?)?,
                provider_id: row.try_get("provider_id")?,
                origin_id: row.try_get("origin_id")?,
                status: row.try_get("status")?,
                last_heartbeat_at: parse_dt(&row.try_get::<String, _>("last_heartbeat_at")?),
                health: serde_json::from_str(&row.try_get::<String, _>("health_json")?)
                    .unwrap_or_default(),
            });
        }
        Ok(out)
    }

    pub async fn list_mappings(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<ConversationMapping>, StorageError> {
        let rows = sqlx::query(
            "SELECT mapping_id, session_id, branch_id, provider_id, native_conversation_id, native_url, active, created_at, updated_at
             FROM conversation_mappings WHERE session_id = ?1 ORDER BY updated_at DESC",
        )
        .bind(session_id.to_string())
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(ConversationMapping {
                mapping_id: parse_uuid(&row.try_get::<String, _>("mapping_id")?)?,
                session_id: parse_uuid(&row.try_get::<String, _>("session_id")?)?,
                branch_id: parse_uuid(&row.try_get::<String, _>("branch_id")?)?,
                provider_id: row.try_get("provider_id")?,
                native_conversation_id: row.try_get("native_conversation_id")?,
                native_url: row.try_get("native_url")?,
                active: row.try_get::<i64, _>("active")? != 0,
                created_at: parse_dt(&row.try_get::<String, _>("created_at")?),
                updated_at: parse_dt(&row.try_get::<String, _>("updated_at")?),
            });
        }
        Ok(out)
    }

    // ---- Transactional Event Sourcing & Projections ----

    pub async fn ingest_event(&self, event: &EventEnvelope) -> Result<IngestResult, StorageError> {
        let started = Instant::now();
        event.validate(true)?;

        let mut tx = self.pool.begin().await?;

        // Check idempotency (event_id OR (session_id, idempotency_key))
        let existing = sqlx::query(
            "SELECT seq_pk, event_id, logical_clock, acknowledged_at
             FROM events
             WHERE event_id = ?1 OR (session_id = ?2 AND idempotency_key = ?3)
             LIMIT 1",
        )
        .bind(event.event_id.to_string())
        .bind(event.session_id.to_string())
        .bind(&event.idempotency_key)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some(row) = existing {
            let seq_pk: i64 = row.try_get("seq_pk")?;
            let existing_id = parse_uuid(&row.try_get::<String, _>("event_id")?)?;
            let clock: i64 = row.try_get("logical_clock")?;
            let ack: Option<String> = row.try_get("acknowledged_at")?;
            tx.commit().await?;
            return Ok(IngestResult {
                event_id: existing_id,
                seq_pk,
                duplicate: true,
                logical_clock: clock as u64,
                acknowledged_at: ack.map(|s| parse_dt(&s)).unwrap_or_else(Utc::now),
                latency_ms: started.elapsed().as_millis() as u64,
            });
        }

        // Compute monotonic logical clock >= max(session_clock, event.logical_clock) + 1
        let current_clock: i64 =
            sqlx::query_scalar("SELECT logical_clock FROM sessions WHERE session_id = ?1")
                .bind(event.session_id.to_string())
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| StorageError::NotFound(format!("session {}", event.session_id)))?;

        let next_clock =
            std::cmp::max(current_clock as u64, event.logical_clock).max(current_clock as u64 + 1);
        let mut normalized = event.clone();
        normalized.logical_clock = next_clock;

        let latency_ms = started.elapsed().as_millis() as i64;
        let seq_pk = insert_event_tx(&mut tx, &normalized, Some(latency_ms)).await?;

        // Apply materialized projections inside the exact same transaction
        apply_event_projection_tx(&mut tx, &normalized).await?;

        // Advance session logical clock and updated_at
        let now_str = Utc::now().to_rfc3339();
        sqlx::query(
            "UPDATE sessions SET logical_clock = ?1, version = version + 1, updated_at = ?2 WHERE session_id = ?3",
        )
        .bind(next_clock as i64)
        .bind(&now_str)
        .bind(normalized.session_id.to_string())
        .execute(&mut *tx)
        .await?;

        // Update sync cursor for origin
        let cursor_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO sync_cursors (cursor_id, session_id, origin_id, last_seq_pk, last_logical_clock, last_event_id, pending_count, retry_count, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 0, ?7)
             ON CONFLICT(session_id, origin_id) DO UPDATE SET
               last_seq_pk = MAX(sync_cursors.last_seq_pk, excluded.last_seq_pk),
               last_logical_clock = MAX(sync_cursors.last_logical_clock, excluded.last_logical_clock),
               last_event_id = excluded.last_event_id,
               updated_at = excluded.updated_at",
        )
        .bind(cursor_id.to_string())
        .bind(normalized.session_id.to_string())
        .bind(&normalized.origin_id)
        .bind(seq_pk)
        .bind(next_clock as i64)
        .bind(normalized.event_id.to_string())
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(IngestResult {
            event_id: normalized.event_id,
            seq_pk,
            duplicate: false,
            logical_clock: next_clock,
            acknowledged_at: Utc::now(),
            latency_ms: started.elapsed().as_millis() as u64,
        })
    }

    pub async fn list_events(
        &self,
        session_id: Uuid,
        after_seq_pk: Option<i64>,
        limit: i64,
    ) -> Result<Vec<(i64, EventEnvelope, String, Option<i64>)>, StorageError> {
        let after = after_seq_pk.unwrap_or(0);
        let rows = sqlx::query(
            "SELECT seq_pk, event_id, protocol_version, session_id, branch_id, origin_id, provider_id, native_conversation_id, native_message_id, event_type, logical_clock, sequence, parent_event_ids_json, correlation_id, idempotency_key, timestamp, payload_json, content_hash, schema_version, delivery_status, latency_ms
             FROM events
             WHERE session_id = ?1 AND seq_pk > ?2
             ORDER BY logical_clock ASC, sequence ASC, event_id ASC
             LIMIT ?3",
        )
        .bind(session_id.to_string())
        .bind(after)
        .bind(limit.clamp(1, 5000))
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let seq_pk: i64 = row.try_get("seq_pk")?;
            let delivery_status: String = row.try_get("delivery_status")?;
            let latency_ms: Option<i64> = row.try_get("latency_ms")?;
            let env = row_to_event(&row)?;
            out.push((seq_pk, env, delivery_status, latency_ms));
        }
        Ok(out)
    }

    pub async fn list_recent_events_global(
        &self,
        limit: i64,
    ) -> Result<Vec<(i64, EventEnvelope, String, Option<i64>)>, StorageError> {
        let rows = sqlx::query(
            "SELECT seq_pk, event_id, protocol_version, session_id, branch_id, origin_id, provider_id, native_conversation_id, native_message_id, event_type, logical_clock, sequence, parent_event_ids_json, correlation_id, idempotency_key, timestamp, payload_json, content_hash, schema_version, delivery_status, latency_ms
             FROM events
             ORDER BY seq_pk DESC
             LIMIT ?1",
        )
        .bind(limit.clamp(1, 500))
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let seq_pk: i64 = row.try_get("seq_pk")?;
            let delivery_status: String = row.try_get("delivery_status")?;
            let latency_ms: Option<i64> = row.try_get("latency_ms")?;
            out.push((seq_pk, row_to_event(&row)?, delivery_status, latency_ms));
        }
        Ok(out)
    }

    // ---- Messages ----

    pub async fn list_messages(
        &self,
        session_id: Uuid,
        branch_id: Option<Uuid>,
        include_excluded: bool,
    ) -> Result<Vec<Message>, StorageError> {
        let rows = match (branch_id, include_excluded) {
            (Some(bid), true) => {
                sqlx::query(
                    "SELECT * FROM messages WHERE session_id = ?1 AND branch_id = ?2 AND deleted = 0
                     ORDER BY logical_clock ASC, sequence ASC, message_id ASC",
                )
                .bind(session_id.to_string())
                .bind(bid.to_string())
                .fetch_all(&self.pool)
                .await?
            }
            (Some(bid), false) => {
                sqlx::query(
                    "SELECT * FROM messages WHERE session_id = ?1 AND branch_id = ?2 AND deleted = 0 AND excluded_from_sync = 0
                     ORDER BY logical_clock ASC, sequence ASC, message_id ASC",
                )
                .bind(session_id.to_string())
                .bind(bid.to_string())
                .fetch_all(&self.pool)
                .await?
            }
            (None, true) => {
                sqlx::query(
                    "SELECT * FROM messages WHERE session_id = ?1 AND deleted = 0
                     ORDER BY logical_clock ASC, sequence ASC, message_id ASC",
                )
                .bind(session_id.to_string())
                .fetch_all(&self.pool)
                .await?
            }
            (None, false) => {
                sqlx::query(
                    "SELECT * FROM messages WHERE session_id = ?1 AND deleted = 0 AND excluded_from_sync = 0
                     ORDER BY logical_clock ASC, sequence ASC, message_id ASC",
                )
                .bind(session_id.to_string())
                .fetch_all(&self.pool)
                .await?
            }
        };
        rows.iter().map(row_to_message).collect()
    }

    pub async fn set_message_excluded(
        &self,
        message_id: Uuid,
        excluded: bool,
    ) -> Result<(), StorageError> {
        let res = sqlx::query(
            "UPDATE messages SET excluded_from_sync = ?1, updated_at = ?2 WHERE message_id = ?3",
        )
        .bind(if excluded { 1i64 } else { 0i64 })
        .bind(Utc::now().to_rfc3339())
        .bind(message_id.to_string())
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(StorageError::NotFound(format!("message {message_id}")));
        }
        Ok(())
    }

    pub async fn search_messages(
        &self,
        query: &str,
        session_id: Option<Uuid>,
        limit: i64,
    ) -> Result<Vec<Message>, StorageError> {
        let pat = format!("%{}%", query.trim());
        let rows = if let Some(sid) = session_id {
            sqlx::query(
                "SELECT * FROM messages WHERE session_id = ?1 AND deleted = 0 AND plain_text LIKE ?2
                 ORDER BY created_at DESC LIMIT ?3",
            )
            .bind(sid.to_string())
            .bind(&pat)
            .bind(limit.clamp(1, 200))
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query(
                "SELECT * FROM messages WHERE deleted = 0 AND plain_text LIKE ?1
                 ORDER BY created_at DESC LIMIT ?2",
            )
            .bind(&pat)
            .bind(limit.clamp(1, 200))
            .fetch_all(&self.pool)
            .await?
        };
        rows.iter().map(row_to_message).collect()
    }

    // ---- Sync Cursors & Conflicts ----

    pub async fn list_sync_cursors(
        &self,
        session_id: Option<Uuid>,
    ) -> Result<Vec<SyncCursor>, StorageError> {
        let rows = if let Some(sid) = session_id {
            sqlx::query("SELECT * FROM sync_cursors WHERE session_id = ?1 ORDER BY updated_at DESC")
                .bind(sid.to_string())
                .fetch_all(&self.pool)
                .await?
        } else {
            sqlx::query("SELECT * FROM sync_cursors ORDER BY updated_at DESC")
                .fetch_all(&self.pool)
                .await?
        };
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let last_eid: Option<String> = row.try_get("last_event_id")?;
            out.push(SyncCursor {
                cursor_id: parse_uuid(&row.try_get::<String, _>("cursor_id")?)?,
                session_id: parse_uuid(&row.try_get::<String, _>("session_id")?)?,
                origin_id: row.try_get("origin_id")?,
                last_seq_pk: row.try_get("last_seq_pk")?,
                last_logical_clock: row.try_get::<i64, _>("last_logical_clock")? as u64,
                last_event_id: last_eid.and_then(|s| Uuid::parse_str(&s).ok()),
                pending_count: row.try_get::<i64, _>("pending_count")? as u64,
                retry_count: row.try_get::<i64, _>("retry_count")? as u64,
                last_error: row.try_get("last_error")?,
                updated_at: parse_dt(&row.try_get::<String, _>("updated_at")?),
            });
        }
        Ok(out)
    }

    pub async fn record_conflict(
        &self,
        session_id: Uuid,
        branch_id: Uuid,
        event_a_id: Uuid,
        event_b_id: Uuid,
        reason: &str,
    ) -> Result<SyncConflict, StorageError> {
        let conflict_id = Uuid::now_v7();
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO sync_conflicts (conflict_id, session_id, branch_id, event_a_id, event_b_id, reason, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'open', ?7)",
        )
        .bind(conflict_id.to_string())
        .bind(session_id.to_string())
        .bind(branch_id.to_string())
        .bind(event_a_id.to_string())
        .bind(event_b_id.to_string())
        .bind(reason)
        .bind(now.to_rfc3339())
        .execute(&self.pool)
        .await?;

        Ok(SyncConflict {
            conflict_id,
            session_id,
            branch_id,
            event_a_id,
            event_b_id,
            reason: reason.to_string(),
            status: "open".to_string(),
            resolution: None,
            created_at: now,
            resolved_at: None,
        })
    }

    pub async fn list_conflicts(
        &self,
        session_id: Option<Uuid>,
    ) -> Result<Vec<SyncConflict>, StorageError> {
        let rows = if let Some(sid) = session_id {
            sqlx::query(
                "SELECT * FROM sync_conflicts WHERE session_id = ?1 ORDER BY created_at DESC",
            )
            .bind(sid.to_string())
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query("SELECT * FROM sync_conflicts ORDER BY created_at DESC")
                .fetch_all(&self.pool)
                .await?
        };
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let res_json: Option<String> = row.try_get("resolution_json")?;
            let resolved_at: Option<String> = row.try_get("resolved_at")?;
            out.push(SyncConflict {
                conflict_id: parse_uuid(&row.try_get::<String, _>("conflict_id")?)?,
                session_id: parse_uuid(&row.try_get::<String, _>("session_id")?)?,
                branch_id: parse_uuid(&row.try_get::<String, _>("branch_id")?)?,
                event_a_id: parse_uuid(&row.try_get::<String, _>("event_a_id")?)?,
                event_b_id: parse_uuid(&row.try_get::<String, _>("event_b_id")?)?,
                reason: row.try_get("reason")?,
                status: row.try_get("status")?,
                resolution: res_json.and_then(|s| serde_json::from_str(&s).ok()),
                created_at: parse_dt(&row.try_get::<String, _>("created_at")?),
                resolved_at: resolved_at.map(|s| parse_dt(&s)),
            });
        }
        Ok(out)
    }

    // ---- Checkpoints ----

    pub async fn create_checkpoint(
        &self,
        session_id: Uuid,
        branch_id: Uuid,
        label: &str,
        description: &str,
    ) -> Result<CheckpointRecord, StorageError> {
        let session = self.get_session(session_id).await?;
        let msgs = self
            .list_messages(session_id, Some(branch_id), true)
            .await?;
        let head_message_id = msgs.last().map(|m| m.message_id);
        let max_seq: i64 =
            sqlx::query_scalar("SELECT COALESCE(MAX(seq_pk), 0) FROM events WHERE session_id = ?1")
                .bind(session_id.to_string())
                .fetch_one(&self.pool)
                .await?;

        let checkpoint_id = Uuid::now_v7();
        let now = Utc::now();
        let snapshot = serde_json::json!({
            "session": session,
            "branch_id": branch_id,
            "message_ids": msgs.iter().map(|m| m.message_id).collect::<Vec<_>>(),
            "message_count": msgs.len(),
            "note": "SessionMesh-managed local checkpoint (does not roll back external provider native state)"
        });

        sqlx::query(
            "INSERT INTO checkpoints (checkpoint_id, session_id, branch_id, label, description, event_seq_pk, logical_clock, head_message_id, snapshot_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        )
        .bind(checkpoint_id.to_string())
        .bind(session_id.to_string())
        .bind(branch_id.to_string())
        .bind(label)
        .bind(description)
        .bind(max_seq)
        .bind(session.logical_clock as i64)
        .bind(head_message_id.map(|u| u.to_string()))
        .bind(serde_json::to_string(&snapshot)?)
        .bind(now.to_rfc3339())
        .execute(&self.pool)
        .await?;

        Ok(CheckpointRecord {
            checkpoint_id,
            session_id,
            branch_id,
            label: label.to_string(),
            description: description.to_string(),
            event_seq_pk: max_seq,
            logical_clock: session.logical_clock,
            head_message_id,
            snapshot,
            created_at: now,
        })
    }

    pub async fn list_checkpoints(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<CheckpointRecord>, StorageError> {
        let rows =
            sqlx::query("SELECT * FROM checkpoints WHERE session_id = ?1 ORDER BY created_at DESC")
                .bind(session_id.to_string())
                .fetch_all(&self.pool)
                .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let head: Option<String> = row.try_get("head_message_id")?;
            out.push(CheckpointRecord {
                checkpoint_id: parse_uuid(&row.try_get::<String, _>("checkpoint_id")?)?,
                session_id: parse_uuid(&row.try_get::<String, _>("session_id")?)?,
                branch_id: parse_uuid(&row.try_get::<String, _>("branch_id")?)?,
                label: row.try_get("label")?,
                description: row.try_get("description")?,
                event_seq_pk: row.try_get("event_seq_pk")?,
                logical_clock: row.try_get::<i64, _>("logical_clock")? as u64,
                head_message_id: head.and_then(|s| Uuid::parse_str(&s).ok()),
                snapshot: serde_json::from_str(&row.try_get::<String, _>("snapshot_json")?)
                    .unwrap_or_default(),
                created_at: parse_dt(&row.try_get::<String, _>("created_at")?),
            });
        }
        Ok(out)
    }

    /// Restore a SessionMesh-managed checkpoint by creating a new non-destructive branch at the checkpoint's head message.
    pub async fn restore_checkpoint(
        &self,
        checkpoint_id: Uuid,
    ) -> Result<SessionBranch, StorageError> {
        let row = sqlx::query("SELECT * FROM checkpoints WHERE checkpoint_id = ?1")
            .bind(checkpoint_id.to_string())
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StorageError::NotFound(format!("checkpoint {checkpoint_id}")))?;
        let session_id = parse_uuid(&row.try_get::<String, _>("session_id")?)?;
        let branch_id = parse_uuid(&row.try_get::<String, _>("branch_id")?)?;
        let label: String = row.try_get("label")?;
        let head: Option<String> = row.try_get("head_message_id")?;
        let fork_msg = head.and_then(|s| Uuid::parse_str(&s).ok());
        let branch_name = format!("restore-{}", label.replace(' ', "-"));
        let new_branch = self
            .create_branch(session_id, &branch_name, branch_id, fork_msg)
            .await?;
        self.update_session(
            session_id,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(new_branch.branch_id),
        )
        .await?;
        Ok(new_branch)
    }

    // ---- Shared Memory (with FTS5) ----

    #[allow(clippy::too_many_arguments)]
    pub async fn create_memory(
        &self,
        session_id: Option<Uuid>,
        project_key: Option<&str>,
        scope: &str,
        category: &str,
        title: &str,
        content: &str,
        source: &str,
        privacy_level: &str,
        expires_at: Option<DateTime<Utc>>,
    ) -> Result<MemoryEntry, StorageError> {
        let memory_id = Uuid::now_v7();
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        sqlx::query(
            "INSERT INTO memory_entries (memory_id, session_id, project_key, scope, category, title, content, source, privacy_level, enabled, version, expires_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, 1, ?10, ?11, ?11)",
        )
        .bind(memory_id.to_string())
        .bind(session_id.map(|u| u.to_string()))
        .bind(project_key)
        .bind(scope)
        .bind(category)
        .bind(title)
        .bind(content)
        .bind(source)
        .bind(privacy_level)
        .bind(expires_at.map(|d| d.to_rfc3339()))
        .bind(&now_str)
        .execute(&self.pool)
        .await?;

        Ok(MemoryEntry {
            memory_id,
            session_id,
            project_key: project_key.map(str::to_string),
            scope: scope.to_string(),
            category: category.to_string(),
            title: title.to_string(),
            content: content.to_string(),
            source: source.to_string(),
            privacy_level: privacy_level.to_string(),
            enabled: true,
            version: 1,
            expires_at,
            created_at: now,
            updated_at: now,
        })
    }

    pub async fn list_memory(
        &self,
        session_id: Option<Uuid>,
        scope: Option<&str>,
    ) -> Result<Vec<MemoryEntry>, StorageError> {
        let rows = match (session_id, scope) {
            (Some(sid), Some(sc)) => {
                sqlx::query(
                    "SELECT * FROM memory_entries WHERE (session_id = ?1 OR session_id IS NULL) AND scope = ?2 ORDER BY updated_at DESC",
                )
                .bind(sid.to_string())
                .bind(sc)
                .fetch_all(&self.pool)
                .await?
            }
            (Some(sid), None) => {
                sqlx::query(
                    "SELECT * FROM memory_entries WHERE session_id = ?1 OR scope IN ('user', 'project') ORDER BY updated_at DESC",
                )
                .bind(sid.to_string())
                .fetch_all(&self.pool)
                .await?
            }
            (None, Some(sc)) => {
                sqlx::query("SELECT * FROM memory_entries WHERE scope = ?1 ORDER BY updated_at DESC")
                    .bind(sc)
                    .fetch_all(&self.pool)
                    .await?
            }
            (None, None) => {
                sqlx::query("SELECT * FROM memory_entries ORDER BY updated_at DESC")
                    .fetch_all(&self.pool)
                    .await?
            }
        };
        rows.iter().map(row_to_memory).collect()
    }

    pub async fn search_memory_fts(
        &self,
        raw_query: &str,
    ) -> Result<Vec<MemoryEntry>, StorageError> {
        // Sanitize FTS5 query tokens to prevent syntax/injection errors
        let safe_tokens: Vec<String> = raw_query
            .split_whitespace()
            .map(|t| {
                t.chars()
                    .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                    .collect::<String>()
            })
            .filter(|t| !t.is_empty())
            .map(|t| format!("\"{t}\"*"))
            .collect();
        if safe_tokens.is_empty() {
            return self.list_memory(None, None).await;
        }
        let fts_expr = safe_tokens.join(" OR ");
        let rows = sqlx::query(
            "SELECT m.* FROM memory_entries m
             JOIN memory_entries_fts f ON m.rowid = f.rowid
             WHERE memory_entries_fts MATCH ?1
             ORDER BY rank LIMIT 100",
        )
        .bind(&fts_expr)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_memory).collect()
    }

    pub async fn update_memory(
        &self,
        memory_id: Uuid,
        title: Option<&str>,
        content: Option<&str>,
        enabled: Option<bool>,
        privacy_level: Option<&str>,
    ) -> Result<MemoryEntry, StorageError> {
        let row = sqlx::query("SELECT * FROM memory_entries WHERE memory_id = ?1")
            .bind(memory_id.to_string())
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StorageError::NotFound(format!("memory {memory_id}")))?;
        let mut m = row_to_memory(&row)?;
        if let Some(t) = title {
            m.title = t.to_string();
        }
        if let Some(c) = content {
            m.content = c.to_string();
        }
        if let Some(e) = enabled {
            m.enabled = e;
        }
        if let Some(p) = privacy_level {
            m.privacy_level = p.to_string();
        }
        m.version += 1;
        m.updated_at = Utc::now();

        sqlx::query(
            "UPDATE memory_entries SET title=?1, content=?2, enabled=?3, privacy_level=?4, version=?5, updated_at=?6 WHERE memory_id=?7",
        )
        .bind(&m.title)
        .bind(&m.content)
        .bind(if m.enabled { 1i64 } else { 0i64 })
        .bind(&m.privacy_level)
        .bind(m.version as i64)
        .bind(m.updated_at.to_rfc3339())
        .bind(memory_id.to_string())
        .execute(&self.pool)
        .await?;
        Ok(m)
    }

    pub async fn delete_memory(&self, memory_id: Uuid) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM memory_entries WHERE memory_id = ?1")
            .bind(memory_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---- Artifacts Metadata ----

    #[allow(clippy::too_many_arguments)]
    pub async fn record_artifact(
        &self,
        session_id: Option<Uuid>,
        filename: &str,
        mime_type: &str,
        content_hash: &str,
        size_bytes: u64,
        compressed: bool,
        source_provider: &str,
        storage_rel_path: &str,
    ) -> Result<ArtifactRecord, StorageError> {
        let artifact_id = Uuid::now_v7();
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO artifacts (artifact_id, filename, mime_type, content_hash, size_bytes, compressed, source_provider, version, access_policy_json, storage_rel_path, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, '{\"allow_cross_provider\":true}', ?8, ?9)",
        )
        .bind(artifact_id.to_string())
        .bind(filename)
        .bind(mime_type)
        .bind(content_hash)
        .bind(size_bytes as i64)
        .bind(if compressed { 1i64 } else { 0i64 })
        .bind(source_provider)
        .bind(storage_rel_path)
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO artifact_versions (artifact_version_id, artifact_id, version, content_hash, size_bytes, storage_rel_path, created_at)
             VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6)",
        )
        .bind(Uuid::now_v7().to_string())
        .bind(artifact_id.to_string())
        .bind(content_hash)
        .bind(size_bytes as i64)
        .bind(storage_rel_path)
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        if let Some(sid) = session_id {
            sqlx::query(
                "INSERT OR IGNORE INTO session_artifacts (session_id, artifact_id, attached_at) VALUES (?1, ?2, ?3)",
            )
            .bind(sid.to_string())
            .bind(artifact_id.to_string())
            .bind(&now_str)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;

        Ok(ArtifactRecord {
            artifact_id,
            filename: filename.to_string(),
            mime_type: mime_type.to_string(),
            content_hash: content_hash.to_string(),
            size_bytes,
            compressed,
            source_provider: source_provider.to_string(),
            version: 1,
            access_policy: serde_json::json!({"allow_cross_provider": true}),
            created_at: now,
        })
    }

    pub async fn get_artifact_with_path(
        &self,
        artifact_id: Uuid,
    ) -> Result<(ArtifactRecord, String), StorageError> {
        let row = sqlx::query("SELECT * FROM artifacts WHERE artifact_id = ?1")
            .bind(artifact_id.to_string())
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| StorageError::NotFound(format!("artifact {artifact_id}")))?;
        let rel_path: String = row.try_get("storage_rel_path")?;
        Ok((row_to_artifact(&row)?, rel_path))
    }

    pub async fn list_artifacts(
        &self,
        session_id: Option<Uuid>,
    ) -> Result<Vec<ArtifactRecord>, StorageError> {
        let rows = if let Some(sid) = session_id {
            sqlx::query(
                "SELECT a.* FROM artifacts a
                 JOIN session_artifacts sa ON a.artifact_id = sa.artifact_id
                 WHERE sa.session_id = ?1 ORDER BY a.created_at DESC",
            )
            .bind(sid.to_string())
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query("SELECT * FROM artifacts ORDER BY created_at DESC")
                .fetch_all(&self.pool)
                .await?
        };
        rows.iter().map(row_to_artifact).collect()
    }

    // ---- Context Snapshots & Transfers ----

    pub async fn save_context_snapshot(&self, ctx: &CompiledContext) -> Result<(), StorageError> {
        let included_ids: Vec<Uuid> = ctx.included_messages.iter().map(|m| m.message_id).collect();
        sqlx::query(
            "INSERT INTO context_snapshots (snapshot_id, session_id, branch_id, target_provider, policy, revision_hash, estimated_tokens, actual_tokens, included_message_ids_json, excluded_message_ids_json, compiled_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        )
        .bind(ctx.snapshot_id.to_string())
        .bind(ctx.session_id.to_string())
        .bind(ctx.branch_id.to_string())
        .bind(&ctx.target_provider)
        .bind(ctx.policy.as_str())
        .bind(&ctx.revision_hash)
        .bind(ctx.estimated_tokens as i64)
        .bind(ctx.actual_tokens.map(|v| v as i64))
        .bind(serde_json::to_string(&included_ids)?)
        .bind(serde_json::to_string(&ctx.excluded_message_ids)?)
        .bind(serde_json::to_string(ctx)?)
        .bind(ctx.created_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn record_context_transfer(
        &self,
        snapshot_id: Uuid,
        session_id: Uuid,
        source_provider: &str,
        destination_provider: &str,
        mode: &str,
        status: &str,
        authorized_by_user: bool,
        error_message: Option<&str>,
    ) -> Result<ContextTransfer, StorageError> {
        let transfer_id = Uuid::now_v7();
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        sqlx::query(
            "INSERT INTO context_transfers (transfer_id, snapshot_id, session_id, source_provider, destination_provider, mode, status, authorized_by_user, error_message, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
        )
        .bind(transfer_id.to_string())
        .bind(snapshot_id.to_string())
        .bind(session_id.to_string())
        .bind(source_provider)
        .bind(destination_provider)
        .bind(mode)
        .bind(status)
        .bind(if authorized_by_user { 1i64 } else { 0i64 })
        .bind(error_message)
        .bind(&now_str)
        .execute(&self.pool)
        .await?;

        Ok(ContextTransfer {
            transfer_id,
            snapshot_id,
            session_id,
            source_provider: source_provider.to_string(),
            destination_provider: destination_provider.to_string(),
            mode: mode.to_string(),
            status: status.to_string(),
            authorized_by_user,
            error_message: error_message.map(str::to_string),
            created_at: now,
            updated_at: now,
        })
    }

    pub async fn list_context_transfers(
        &self,
        session_id: Option<Uuid>,
    ) -> Result<Vec<ContextTransfer>, StorageError> {
        let rows = if let Some(sid) = session_id {
            sqlx::query(
                "SELECT * FROM context_transfers WHERE session_id = ?1 ORDER BY created_at DESC LIMIT 100",
            )
            .bind(sid.to_string())
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query("SELECT * FROM context_transfers ORDER BY created_at DESC LIMIT 100")
                .fetch_all(&self.pool)
                .await?
        };
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(ContextTransfer {
                transfer_id: parse_uuid(&row.try_get::<String, _>("transfer_id")?)?,
                snapshot_id: parse_uuid(&row.try_get::<String, _>("snapshot_id")?)?,
                session_id: parse_uuid(&row.try_get::<String, _>("session_id")?)?,
                source_provider: row.try_get("source_provider")?,
                destination_provider: row.try_get("destination_provider")?,
                mode: row.try_get("mode")?,
                status: row.try_get("status")?,
                authorized_by_user: row.try_get::<i64, _>("authorized_by_user")? != 0,
                error_message: row.try_get("error_message")?,
                created_at: parse_dt(&row.try_get::<String, _>("created_at")?),
                updated_at: parse_dt(&row.try_get::<String, _>("updated_at")?),
            });
        }
        Ok(out)
    }

    // ---- Audit Logs & Settings ----

    pub async fn write_audit_log(
        &self,
        actor: &str,
        action: &str,
        resource_type: &str,
        resource_id: Option<&str>,
        outcome: &str,
        details: serde_json::Value,
    ) -> Result<(), StorageError> {
        let safe_details = redact_json_value(&details);
        sqlx::query(
            "INSERT INTO audit_logs (audit_id, actor, action, resource_type, resource_id, outcome, details_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )
        .bind(Uuid::now_v7().to_string())
        .bind(actor)
        .bind(action)
        .bind(resource_type)
        .bind(resource_id)
        .bind(outcome)
        .bind(serde_json::to_string(&safe_details)?)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_audit_logs(&self, limit: i64) -> Result<Vec<AuditLogEntry>, StorageError> {
        let rows = sqlx::query("SELECT * FROM audit_logs ORDER BY created_at DESC LIMIT ?1")
            .bind(limit.clamp(1, 500))
            .fetch_all(&self.pool)
            .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(AuditLogEntry {
                audit_id: parse_uuid(&row.try_get::<String, _>("audit_id")?)?,
                actor: row.try_get("actor")?,
                action: row.try_get("action")?,
                resource_type: row.try_get("resource_type")?,
                resource_id: row.try_get("resource_id")?,
                outcome: row.try_get("outcome")?,
                details: serde_json::from_str(&row.try_get::<String, _>("details_json")?)
                    .unwrap_or_default(),
                created_at: parse_dt(&row.try_get::<String, _>("created_at")?),
            });
        }
        Ok(out)
    }

    pub async fn set_setting(
        &self,
        key: &str,
        value: &serde_json::Value,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO application_settings (setting_key, setting_value_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(setting_key) DO UPDATE SET setting_value_json=excluded.setting_value_json, updated_at=excluded.updated_at",
        )
        .bind(key)
        .bind(serde_json::to_string(value)?)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_all_settings(
        &self,
    ) -> Result<std::collections::BTreeMap<String, serde_json::Value>, StorageError> {
        let rows = sqlx::query("SELECT setting_key, setting_value_json FROM application_settings")
            .fetch_all(&self.pool)
            .await?;
        let mut out = std::collections::BTreeMap::new();
        for row in rows {
            let k: String = row.try_get("setting_key")?;
            let v: String = row.try_get("setting_value_json")?;
            out.insert(
                k,
                serde_json::from_str(&v).unwrap_or(serde_json::Value::Null),
            );
        }
        Ok(out)
    }
}

async fn insert_event_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    ev: &EventEnvelope,
    latency_ms: Option<i64>,
) -> Result<i64, StorageError> {
    let now_str = Utc::now().to_rfc3339();
    let parent_json = serde_json::to_string(&ev.parent_event_ids)?;
    let payload_json = serde_json::to_string(&ev.payload)?;

    let res = sqlx::query(
        "INSERT INTO events (event_id, protocol_version, session_id, branch_id, origin_id, provider_id, native_conversation_id, native_message_id, event_type, logical_clock, sequence, parent_event_ids_json, correlation_id, idempotency_key, timestamp, payload_json, content_hash, schema_version, delivery_status, acknowledged_at, latency_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, 'acknowledged', ?19, ?20)",
    )
    .bind(ev.event_id.to_string())
    .bind(&ev.protocol_version)
    .bind(ev.session_id.to_string())
    .bind(ev.branch_id.to_string())
    .bind(&ev.origin_id)
    .bind(&ev.provider_id)
    .bind(&ev.native_conversation_id)
    .bind(&ev.native_message_id)
    .bind(ev.event_type.as_str())
    .bind(ev.logical_clock as i64)
    .bind(ev.sequence as i64)
    .bind(&parent_json)
    .bind(ev.correlation_id.map(|u| u.to_string()))
    .bind(&ev.idempotency_key)
    .bind(ev.timestamp.to_rfc3339())
    .bind(&payload_json)
    .bind(&ev.content_hash)
    .bind(ev.schema_version as i64)
    .bind(&now_str)
    .bind(latency_ms)
    .execute(&mut **tx)
    .await?;

    for parent in &ev.parent_event_ids {
        sqlx::query(
            "INSERT OR IGNORE INTO event_dependencies (event_id, parent_event_id) VALUES (?1, ?2)",
        )
        .bind(ev.event_id.to_string())
        .bind(parent.to_string())
        .execute(&mut **tx)
        .await?;
    }

    Ok(res.last_insert_rowid())
}

async fn apply_event_projection_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    ev: &EventEnvelope,
) -> Result<(), StorageError> {
    match ev.event_type {
        EventType::MessageCreated | EventType::MessageCompleted | EventType::MessageRegenerated => {
            let msg_id = ev
                .payload
                .get("message_id")
                .and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok())
                .unwrap_or_else(Uuid::now_v7);
            let role = ev
                .payload
                .get("role")
                .and_then(|v| v.as_str())
                .map(MessageRole::parse)
                .unwrap_or(MessageRole::User);
            let blocks: Vec<ContentBlock> = ev
                .payload
                .get("blocks")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_else(|| {
                    let text = ev
                        .payload
                        .get("text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    vec![ContentBlock::Text { text }]
                });
            let plain_text = blocks_to_plain_text(&blocks);
            let content_hash = compute_sha256_hex(plain_text.as_bytes());
            let excluded = ev
                .payload
                .get("excluded_from_sync")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let model_id = ev
                .payload
                .get("model_id")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let parent_msg_id = ev
                .payload
                .get("parent_message_id")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let actual_in = ev
                .payload
                .get("actual_input_tokens")
                .and_then(|v| v.as_i64());
            let actual_out = ev
                .payload
                .get("actual_output_tokens")
                .and_then(|v| v.as_i64());
            let now_str = ev.timestamp.to_rfc3339();
            let blocks_json = serde_json::to_string(&blocks)?;

            sqlx::query(
                "INSERT INTO messages (message_id, session_id, branch_id, parent_message_id, role, provider_id, model_id, origin_id, native_conversation_id, native_message_id, blocks_json, plain_text, content_hash, logical_clock, sequence, excluded_from_sync, deleted, version, actual_input_tokens, actual_output_tokens, metadata_json, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 0, 1, ?17, ?18, '{}', ?19, ?19)
                 ON CONFLICT(message_id) DO UPDATE SET
                   blocks_json = excluded.blocks_json,
                   plain_text = excluded.plain_text,
                   content_hash = excluded.content_hash,
                   version = messages.version + 1,
                   actual_input_tokens = COALESCE(excluded.actual_input_tokens, messages.actual_input_tokens),
                   actual_output_tokens = COALESCE(excluded.actual_output_tokens, messages.actual_output_tokens),
                   updated_at = excluded.updated_at",
            )
            .bind(msg_id.to_string())
            .bind(ev.session_id.to_string())
            .bind(ev.branch_id.to_string())
            .bind(parent_msg_id)
            .bind(role.as_str())
            .bind(&ev.provider_id)
            .bind(model_id)
            .bind(&ev.origin_id)
            .bind(&ev.native_conversation_id)
            .bind(&ev.native_message_id)
            .bind(&blocks_json)
            .bind(&plain_text)
            .bind(&content_hash)
            .bind(ev.logical_clock as i64)
            .bind(ev.sequence as i64)
            .bind(if excluded { 1i64 } else { 0i64 })
            .bind(actual_in)
            .bind(actual_out)
            .bind(&now_str)
            .execute(&mut **tx)
            .await?;

            sqlx::query(
                "INSERT INTO message_versions (version_id, message_id, version, blocks_json, plain_text, content_hash, reason, created_at)
                 VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7)",
            )
            .bind(Uuid::now_v7().to_string())
            .bind(msg_id.to_string())
            .bind(&blocks_json)
            .bind(&plain_text)
            .bind(&content_hash)
            .bind(ev.event_type.as_str())
            .bind(&now_str)
            .execute(&mut **tx)
            .await?;

            sqlx::query(
                "UPDATE session_branches SET head_message_id = ?1, updated_at = ?2 WHERE branch_id = ?3",
            )
            .bind(msg_id.to_string())
            .bind(&now_str)
            .bind(ev.branch_id.to_string())
            .execute(&mut **tx)
            .await?;
        }
        EventType::MessageUpdated => {
            if let Some(msg_id) = ev.payload.get("message_id").and_then(|v| v.as_str()) {
                let blocks: Vec<ContentBlock> = ev
                    .payload
                    .get("blocks")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                let plain_text = if !blocks.is_empty() {
                    blocks_to_plain_text(&blocks)
                } else {
                    ev.payload
                        .get("text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string()
                };
                let blocks_json = if !blocks.is_empty() {
                    serde_json::to_string(&blocks)?
                } else {
                    serde_json::to_string(&vec![ContentBlock::Text {
                        text: plain_text.clone(),
                    }])?
                };
                let content_hash = compute_sha256_hex(plain_text.as_bytes());
                sqlx::query(
                    "UPDATE messages SET blocks_json=?1, plain_text=?2, content_hash=?3, version=version+1, updated_at=?4 WHERE message_id=?5",
                )
                .bind(&blocks_json)
                .bind(&plain_text)
                .bind(&content_hash)
                .bind(ev.timestamp.to_rfc3339())
                .bind(msg_id)
                .execute(&mut **tx)
                .await?;
            }
        }
        EventType::MessageDeleted => {
            if let Some(msg_id) = ev.payload.get("message_id").and_then(|v| v.as_str()) {
                sqlx::query(
                    "UPDATE messages SET deleted = 1, updated_at = ?1 WHERE message_id = ?2",
                )
                .bind(ev.timestamp.to_rfc3339())
                .bind(msg_id)
                .execute(&mut **tx)
                .await?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn parse_uuid(s: &str) -> Result<Uuid, StorageError> {
    Uuid::parse_str(s).map_err(|e| StorageError::InvalidState(format!("invalid uuid {s}: {e}")))
}

fn parse_dt(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

fn row_to_session(row: &sqlx::sqlite::SqliteRow) -> Result<Session, StorageError> {
    Ok(Session {
        session_id: parse_uuid(&row.try_get::<String, _>("session_id")?)?,
        title: row.try_get("title")?,
        description: row.try_get("description")?,
        active_branch_id: parse_uuid(&row.try_get::<String, _>("active_branch_id")?)?,
        status: row.try_get("status")?,
        shared_instructions: row.try_get("shared_instructions")?,
        tags: serde_json::from_str(&row.try_get::<String, _>("tags_json")?).unwrap_or_default(),
        metadata: serde_json::from_str(&row.try_get::<String, _>("metadata_json")?)
            .unwrap_or_default(),
        privacy: serde_json::from_str(&row.try_get::<String, _>("privacy_json")?)
            .unwrap_or_default(),
        version: row.try_get::<i64, _>("version")? as u64,
        logical_clock: row.try_get::<i64, _>("logical_clock")? as u64,
        created_at: parse_dt(&row.try_get::<String, _>("created_at")?),
        updated_at: parse_dt(&row.try_get::<String, _>("updated_at")?),
    })
}

fn row_to_branch(row: &sqlx::sqlite::SqliteRow) -> Result<SessionBranch, StorageError> {
    let parent: Option<String> = row.try_get("parent_branch_id")?;
    let fork: Option<String> = row.try_get("fork_message_id")?;
    let head: Option<String> = row.try_get("head_message_id")?;
    Ok(SessionBranch {
        branch_id: parse_uuid(&row.try_get::<String, _>("branch_id")?)?,
        session_id: parse_uuid(&row.try_get::<String, _>("session_id")?)?,
        name: row.try_get("name")?,
        parent_branch_id: parent.and_then(|s| Uuid::parse_str(&s).ok()),
        fork_message_id: fork.and_then(|s| Uuid::parse_str(&s).ok()),
        head_message_id: head.and_then(|s| Uuid::parse_str(&s).ok()),
        status: row.try_get("status")?,
        created_at: parse_dt(&row.try_get::<String, _>("created_at")?),
        updated_at: parse_dt(&row.try_get::<String, _>("updated_at")?),
    })
}

fn row_to_message(row: &sqlx::sqlite::SqliteRow) -> Result<Message, StorageError> {
    let parent: Option<String> = row.try_get("parent_message_id")?;
    let role_str: String = row.try_get("role")?;
    Ok(Message {
        message_id: parse_uuid(&row.try_get::<String, _>("message_id")?)?,
        session_id: parse_uuid(&row.try_get::<String, _>("session_id")?)?,
        branch_id: parse_uuid(&row.try_get::<String, _>("branch_id")?)?,
        parent_message_id: parent.and_then(|s| Uuid::parse_str(&s).ok()),
        role: MessageRole::parse(&role_str),
        provider_id: row.try_get("provider_id")?,
        model_id: row.try_get("model_id")?,
        origin_id: row.try_get("origin_id")?,
        native_conversation_id: row.try_get("native_conversation_id")?,
        native_message_id: row.try_get("native_message_id")?,
        blocks: serde_json::from_str(&row.try_get::<String, _>("blocks_json")?).unwrap_or_default(),
        plain_text: row.try_get("plain_text")?,
        content_hash: row.try_get("content_hash")?,
        logical_clock: row.try_get::<i64, _>("logical_clock")? as u64,
        sequence: row.try_get::<i64, _>("sequence")? as u64,
        excluded_from_sync: row.try_get::<i64, _>("excluded_from_sync")? != 0,
        deleted: row.try_get::<i64, _>("deleted")? != 0,
        version: row.try_get::<i64, _>("version")? as u64,
        actual_input_tokens: row
            .try_get::<Option<i64>, _>("actual_input_tokens")?
            .map(|v| v as u64),
        actual_output_tokens: row
            .try_get::<Option<i64>, _>("actual_output_tokens")?
            .map(|v| v as u64),
        metadata: serde_json::from_str(&row.try_get::<String, _>("metadata_json")?)
            .unwrap_or_default(),
        created_at: parse_dt(&row.try_get::<String, _>("created_at")?),
        updated_at: parse_dt(&row.try_get::<String, _>("updated_at")?),
    })
}

fn row_to_event(row: &sqlx::sqlite::SqliteRow) -> Result<EventEnvelope, StorageError> {
    let et_str: String = row.try_get("event_type")?;
    let event_type: EventType = serde_json::from_value(serde_json::Value::String(et_str))?;
    let corr: Option<String> = row.try_get("correlation_id")?;
    Ok(EventEnvelope {
        protocol_version: row.try_get("protocol_version")?,
        event_id: parse_uuid(&row.try_get::<String, _>("event_id")?)?,
        session_id: parse_uuid(&row.try_get::<String, _>("session_id")?)?,
        branch_id: parse_uuid(&row.try_get::<String, _>("branch_id")?)?,
        origin_id: row.try_get("origin_id")?,
        provider_id: row.try_get("provider_id")?,
        native_conversation_id: row.try_get("native_conversation_id")?,
        native_message_id: row.try_get("native_message_id")?,
        event_type,
        logical_clock: row.try_get::<i64, _>("logical_clock")? as u64,
        sequence: row.try_get::<i64, _>("sequence")? as u64,
        parent_event_ids: serde_json::from_str(&row.try_get::<String, _>("parent_event_ids_json")?)
            .unwrap_or_default(),
        correlation_id: corr.and_then(|s| Uuid::parse_str(&s).ok()),
        idempotency_key: row.try_get("idempotency_key")?,
        timestamp: parse_dt(&row.try_get::<String, _>("timestamp")?),
        payload: serde_json::from_str(&row.try_get::<String, _>("payload_json")?)?,
        content_hash: row.try_get("content_hash")?,
        schema_version: row.try_get::<i64, _>("schema_version")? as u32,
    })
}

fn row_to_memory(row: &sqlx::sqlite::SqliteRow) -> Result<MemoryEntry, StorageError> {
    let sid: Option<String> = row.try_get("session_id")?;
    let exp: Option<String> = row.try_get("expires_at")?;
    Ok(MemoryEntry {
        memory_id: parse_uuid(&row.try_get::<String, _>("memory_id")?)?,
        session_id: sid.and_then(|s| Uuid::parse_str(&s).ok()),
        project_key: row.try_get("project_key")?,
        scope: row.try_get("scope")?,
        category: row.try_get("category")?,
        title: row.try_get("title")?,
        content: row.try_get("content")?,
        source: row.try_get("source")?,
        privacy_level: row.try_get("privacy_level")?,
        enabled: row.try_get::<i64, _>("enabled")? != 0,
        version: row.try_get::<i64, _>("version")? as u64,
        expires_at: exp.map(|s| parse_dt(&s)),
        created_at: parse_dt(&row.try_get::<String, _>("created_at")?),
        updated_at: parse_dt(&row.try_get::<String, _>("updated_at")?),
    })
}

fn row_to_artifact(row: &sqlx::sqlite::SqliteRow) -> Result<ArtifactRecord, StorageError> {
    Ok(ArtifactRecord {
        artifact_id: parse_uuid(&row.try_get::<String, _>("artifact_id")?)?,
        filename: row.try_get("filename")?,
        mime_type: row.try_get("mime_type")?,
        content_hash: row.try_get("content_hash")?,
        size_bytes: row.try_get::<i64, _>("size_bytes")? as u64,
        compressed: row.try_get::<i64, _>("compressed")? != 0,
        source_provider: row.try_get("source_provider")?,
        version: row.try_get::<i64, _>("version")? as u64,
        access_policy: serde_json::from_str(&row.try_get::<String, _>("access_policy_json")?)
            .unwrap_or_default(),
        created_at: parse_dt(&row.try_get::<String, _>("created_at")?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sqlite_wal_event_idempotency_and_fts_memory() {
        let tmp = tempfile::tempdir().unwrap();
        let db = Storage::open_path(&tmp.path().join("sessionmesh.db"))
            .await
            .unwrap();
        assert!(db.integrity_check().await.unwrap());

        let (session, branch) = db
            .create_session("Test Session", "desc", "Be concise", &["rust".into()], None)
            .await
            .unwrap();

        let msg_id = Uuid::now_v7();
        let ev = EventEnvelope::new(
            session.session_id,
            branch.branch_id,
            "ext:claude",
            "claude-web",
            EventType::MessageCreated,
            2,
            1,
            "claude:conv1:msg1",
            serde_json::json!({
                "message_id": msg_id,
                "role": "user",
                "blocks": [{"type": "text", "text": "Hello from Claude"}]
            }),
        );
        let r1 = db.ingest_event(&ev).await.unwrap();
        assert!(!r1.duplicate);
        let r2 = db.ingest_event(&ev).await.unwrap();
        assert!(r2.duplicate);
        assert_eq!(r1.seq_pk, r2.seq_pk);

        let msgs = db
            .list_messages(session.session_id, Some(branch.branch_id), true)
            .await
            .unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].plain_text, "Hello from Claude");

        // FTS5 memory search
        db.create_memory(
            Some(session.session_id),
            Some("sessionmesh"),
            "project",
            "decision",
            "SQLite WAL",
            "Use SQLite in WAL mode for crash-safe local persistence.",
            "user",
            "shared",
            None,
        )
        .await
        .unwrap();
        let found = db.search_memory_fts("WAL persistence").await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "SQLite WAL");
    }
}
