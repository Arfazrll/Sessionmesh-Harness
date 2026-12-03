use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sessionmesh_adapters::{
    negotiate_capabilities, AdapterError, CapabilityNegotiationResult, ProviderInvocationRequest,
    ProviderInvocationResponse, ProviderRegistry,
};
use sessionmesh_artifacts::{ArtifactError, ArtifactStore};
use sessionmesh_context::{CompileOptions, ContextCompiler};
use sessionmesh_protocol::{
    compute_sha256_hex, ArtifactRecord, CompiledContext, ContentBlock, ContextTransfer,
    EventEnvelope, EventType, IngestResult, Message, MessageRole, PortableArchiveManifest,
    PortableArtifactBlob, PortableSessionArchive, ProviderDescriptor, Session, SessionBranch,
    USP_PROTOCOL_VERSION,
};
use sessionmesh_security::{generate_scoped_token, redact_secrets, CredentialVault, SecurityError};
use sessionmesh_storage::{Storage, StorageError};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::{broadcast, mpsc, RwLock};
use uuid::Uuid;

pub const EVENT_BUS_CAPACITY: usize = 2048;
pub const DEAD_LETTER_CAPACITY: usize = 256;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("protocol error: {0}")]
    Protocol(#[from] sessionmesh_protocol::ProtocolError),
    #[error("security error: {0}")]
    Security(#[from] SecurityError),
    #[error("artifact error: {0}")]
    Artifact(#[from] ArtifactError),
    #[error("adapter error: {0}")]
    Adapter(#[from] AdapterError),
    #[error("sync denied: {0}")]
    SyncDenied(String),
    #[error("archive validation failed: {0}")]
    InvalidArchive(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BroadcastEvent {
    pub seq_pk: i64,
    pub event: EventEnvelope,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeadLetterRecord {
    pub event_id: Option<Uuid>,
    pub reason: String,
    pub raw_payload: serde_json::Value,
    pub recorded_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeHealth {
    pub status: String,
    pub version: String,
    pub protocol_version: String,
    pub data_dir: String,
    pub db_integrity_ok: bool,
    pub active_sessions: i64,
    pub total_events: i64,
    pub total_messages: i64,
    pub total_artifacts: i64,
    pub artifact_store_bytes: u64,
    pub dead_letter_count: usize,
    pub sync_globally_paused: bool,
}

pub struct SessionMeshRuntime {
    pub data_dir: PathBuf,
    pub storage: Storage,
    pub artifacts: ArtifactStore,
    pub vault: CredentialVault,
    pub providers: ProviderRegistry,
    pub event_tx: broadcast::Sender<BroadcastEvent>,
    pub dead_letters: Arc<RwLock<VecDeque<DeadLetterRecord>>>,
    pub global_sync_paused: Arc<RwLock<bool>>,
}

impl SessionMeshRuntime {
    pub async fn open(data_dir: &Path) -> Result<Arc<Self>, CoreError> {
        std::fs::create_dir_all(data_dir).map_err(|e| {
            CoreError::Security(SecurityError::VaultIo(format!(
                "failed to create data_dir: {e}"
            )))
        })?;
        let db_path = data_dir.join("sessionmesh.db");
        let storage = Storage::open_path(&db_path).await?;
        let artifacts = ArtifactStore::open(data_dir)?;
        let vault = CredentialVault::open(data_dir)?;
        let providers = ProviderRegistry::with_defaults();

        // Ensure default local auth token exists in encrypted vault
        if vault.get_secret("local_auth_token")?.is_none() {
            let token = std::env::var("SESSIONMESH_AUTH_TOKEN")
                .ok()
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| generate_scoped_token("sm_admin"));
            vault.set_secret("local_auth_token", &token)?;
        }

        // Persist provider registry descriptors and capabilities in SQLite
        for desc in providers.list_descriptors(&vault) {
            storage.upsert_provider(&desc).await?;
        }

        let (event_tx, _) = broadcast::channel(EVENT_BUS_CAPACITY);
        Ok(Arc::new(Self {
            data_dir: data_dir.to_path_buf(),
            storage,
            artifacts,
            vault,
            providers,
            event_tx,
            dead_letters: Arc::new(RwLock::new(VecDeque::with_capacity(DEAD_LETTER_CAPACITY))),
            global_sync_paused: Arc::new(RwLock::new(false)),
        }))
    }

    pub fn auth_token(&self) -> Result<String, CoreError> {
        if let Ok(env_tok) = std::env::var("SESSIONMESH_AUTH_TOKEN") {
            if !env_tok.trim().is_empty() {
                return Ok(env_tok);
            }
        }
        Ok(self
            .vault
            .get_secret("local_auth_token")?
            .unwrap_or_default())
    }

    pub fn subscribe(&self) -> broadcast::Receiver<BroadcastEvent> {
        self.event_tx.subscribe()
    }

    pub async fn set_global_sync_paused(&self, paused: bool) {
        let mut g = self.global_sync_paused.write().await;
        *g = paused;
        let _ = self
            .storage
            .write_audit_log(
                "user",
                if paused {
                    "sync.pause_global"
                } else {
                    "sync.resume_global"
                },
                "runtime",
                None,
                "allowed",
                serde_json::json!({ "paused": paused }),
            )
            .await;
    }

    pub async fn health(&self) -> Result<RuntimeHealth, CoreError> {
        let stats = self.storage.stats().await?;
        let artifact_store_bytes = self.artifacts.total_disk_bytes().unwrap_or(0);
        let dead_letter_count = self.dead_letters.read().await.len();
        let sync_globally_paused = *self.global_sync_paused.read().await;
        Ok(RuntimeHealth {
            status: if stats.integrity_ok {
                "healthy".into()
            } else {
                "degraded".into()
            },
            version: env!("CARGO_PKG_VERSION").into(),
            protocol_version: USP_PROTOCOL_VERSION.into(),
            data_dir: self.data_dir.to_string_lossy().into_owned(),
            db_integrity_ok: stats.integrity_ok,
            active_sessions: stats.active_sessions,
            total_events: stats.total_events,
            total_messages: stats.total_messages,
            total_artifacts: stats.total_artifacts,
            artifact_store_bytes,
            dead_letter_count,
            sync_globally_paused,
        })
    }

    pub async fn list_providers(&self) -> Result<Vec<ProviderDescriptor>, CoreError> {
        let descriptors = self.providers.list_descriptors(&self.vault);
        for d in &descriptors {
            let _ = self.storage.upsert_provider(d).await;
        }
        Ok(descriptors)
    }

    pub fn negotiate_provider(
        &self,
        provider_id: &str,
        required: &[&str],
    ) -> Result<CapabilityNegotiationResult, CoreError> {
        let adapter = self
            .providers
            .get(provider_id)
            .ok_or_else(|| CoreError::Adapter(AdapterError::NotFound(provider_id.into())))?;
        let desc = adapter.descriptor(&self.vault);
        Ok(negotiate_capabilities(&desc, required))
    }

    /// Ingest a USP event with policy enforcement, durable WAL persistence, dead-letter capture, and live broadcast.
    pub async fn ingest_event(&self, event: EventEnvelope) -> Result<IngestResult, CoreError> {
        if *self.global_sync_paused.read().await && event.provider_id != "sessionmesh" {
            return Err(CoreError::SyncDenied(
                "global synchronization is paused".into(),
            ));
        }

        // Enforce per-session privacy & provider disconnection policies
        if event.provider_id != "sessionmesh" {
            if let Ok(session) = self.storage.get_session(event.session_id).await {
                if session.privacy.sync_paused {
                    return Err(CoreError::SyncDenied(
                        "synchronization is paused for this session".into(),
                    ));
                }
                if !session.privacy.allowed_providers.is_empty()
                    && !session
                        .privacy
                        .allowed_providers
                        .iter()
                        .any(|p| p == &event.provider_id)
                {
                    return Err(CoreError::SyncDenied(format!(
                        "provider `{}` is not permitted by session privacy policy",
                        event.provider_id
                    )));
                }
            }
            if !self
                .storage
                .is_provider_connected(event.session_id, &event.provider_id)
                .await?
            {
                let _ = self
                    .storage
                    .write_audit_log(
                        &event.origin_id,
                        "event.ingest",
                        "session",
                        Some(&event.session_id.to_string()),
                        "denied",
                        serde_json::json!({
                            "provider_id": event.provider_id,
                            "reason": "provider_disconnected"
                        }),
                    )
                    .await;
                return Err(CoreError::SyncDenied(format!(
                    "provider `{}` is disconnected from session {}",
                    event.provider_id, event.session_id
                )));
            }
        }

        match self.storage.ingest_event(&event).await {
            Ok(res) => {
                if !res.duplicate {
                    let mut normalized = event;
                    normalized.logical_clock = res.logical_clock;
                    let _ = self.event_tx.send(BroadcastEvent {
                        seq_pk: res.seq_pk,
                        event: normalized,
                    });
                }
                Ok(res)
            }
            Err(err) => {
                let mut dlq = self.dead_letters.write().await;
                if dlq.len() >= DEAD_LETTER_CAPACITY {
                    dlq.pop_front();
                }
                dlq.push_back(DeadLetterRecord {
                    event_id: Some(event.event_id),
                    reason: err.to_string(),
                    raw_payload: serde_json::to_value(&event).unwrap_or_default(),
                    recorded_at: Utc::now(),
                });
                Err(CoreError::Storage(err))
            }
        }
    }

    /// Compile provider-compatible context, persist snapshot, and record USP `context.compiled` event.
    pub async fn compile_context(
        &self,
        session_id: Uuid,
        branch_id: Option<Uuid>,
        options: CompileOptions,
    ) -> Result<CompiledContext, CoreError> {
        let session = self.storage.get_session(session_id).await?;
        let target_branch = branch_id.unwrap_or(session.active_branch_id);
        let messages = self
            .storage
            .list_messages(session_id, Some(target_branch), true)
            .await?;
        let memory = self.storage.list_memory(Some(session_id), None).await?;
        let artifacts = self.storage.list_artifacts(Some(session_id)).await?;

        let compiled = ContextCompiler::compile(
            &session,
            target_branch,
            &messages,
            &memory,
            &artifacts,
            &options,
        );
        self.storage.save_context_snapshot(&compiled).await?;

        let ev = EventEnvelope::new(
            session_id,
            target_branch,
            "core:context-compiler",
            "sessionmesh",
            EventType::ContextCompiled,
            session.logical_clock + 1,
            1,
            format!("context.compiled:{}", compiled.snapshot_id),
            serde_json::json!({
                "snapshot_id": compiled.snapshot_id,
                "target_provider": compiled.target_provider,
                "policy": compiled.policy.as_str(),
                "estimated_tokens": compiled.estimated_tokens,
                "included_count": compiled.included_messages.len(),
                "excluded_count": compiled.excluded_message_ids.len(),
                "revision_hash": compiled.revision_hash,
            }),
        );
        let _ = self.ingest_event(ev).await;
        Ok(compiled)
    }

    /// Record an authorized cross-provider handoff transfer.
    #[allow(clippy::too_many_arguments)]
    pub async fn record_handoff(
        &self,
        snapshot_id: Uuid,
        session_id: Uuid,
        source_provider: &str,
        destination_provider: &str,
        mode: &str,
        authorized_by_user: bool,
    ) -> Result<ContextTransfer, CoreError> {
        let status = if authorized_by_user {
            "authorized"
        } else {
            "previewed"
        };
        let transfer = self
            .storage
            .record_context_transfer(
                snapshot_id,
                session_id,
                source_provider,
                destination_provider,
                mode,
                status,
                authorized_by_user,
                None,
            )
            .await?;

        let session = self.storage.get_session(session_id).await?;
        let ev = EventEnvelope::new(
            session_id,
            session.active_branch_id,
            "core:handoff",
            "sessionmesh",
            EventType::ContextApplied,
            session.logical_clock + 1,
            1,
            format!("context.applied:{}", transfer.transfer_id),
            serde_json::json!({
                "transfer_id": transfer.transfer_id,
                "snapshot_id": snapshot_id,
                "source_provider": source_provider,
                "destination_provider": destination_provider,
                "mode": mode,
                "authorized_by_user": authorized_by_user,
            }),
        );
        let _ = self.ingest_event(ev).await;
        Ok(transfer)
    }

    /// Execute a user-authorized turn in Universal Workspace Mode against an API/local/fixture provider,
    /// streaming deltas over the Event Bus and persisting both user and assistant messages transactionally.
    #[allow(clippy::too_many_arguments)]
    pub async fn workspace_send(
        &self,
        session_id: Uuid,
        branch_id: Option<Uuid>,
        provider_id: &str,
        model: Option<String>,
        user_prompt: &str,
        compile_options: Option<CompileOptions>,
        record_user_message: bool,
    ) -> Result<(Message, Message, ProviderInvocationResponse), CoreError> {
        let session = self.storage.get_session(session_id).await?;
        let target_branch = branch_id.unwrap_or(session.active_branch_id);
        let adapter = self
            .providers
            .get(provider_id)
            .ok_or_else(|| CoreError::Adapter(AdapterError::NotFound(provider_id.into())))?;

        let mut opts = compile_options.unwrap_or_default();
        opts.target_provider = provider_id.to_string();
        let compiled = self
            .compile_context(session_id, Some(target_branch), opts)
            .await?;

        let correlation_id = Uuid::now_v7();
        let user_msg_id = Uuid::now_v7();
        if record_user_message {
            let mut user_ev = EventEnvelope::new(
                session_id,
                target_branch,
                "workspace:user",
                provider_id,
                EventType::MessageCreated,
                session.logical_clock + 1,
                1,
                format!("workspace:user:{user_msg_id}"),
                serde_json::json!({
                    "message_id": user_msg_id,
                    "role": "user",
                    "model_id": model,
                    "blocks": [{ "type": "markdown", "markdown": user_prompt }],
                    "excluded_from_sync": false
                }),
            );
            user_ev.correlation_id = Some(correlation_id);
            user_ev.recompute_hash();
            self.ingest_event(user_ev).await?;
        }

        let assistant_msg_id = Uuid::now_v7();
        let (delta_tx, mut delta_rx) = mpsc::channel::<String>(128);
        let bus = self.event_tx.clone();
        let sid_copy = session_id;
        let bid_copy = target_branch;
        let pid_copy = provider_id.to_string();
        let stream_task = tokio::spawn(async move {
            let mut seq = 1u64;
            while let Some(delta) = delta_rx.recv().await {
                let mut ev = EventEnvelope::new(
                    sid_copy,
                    bid_copy,
                    format!("adapter:{pid_copy}"),
                    pid_copy.clone(),
                    EventType::MessageDelta,
                    0,
                    seq,
                    format!("delta:{assistant_msg_id}:{seq}"),
                    serde_json::json!({
                        "message_id": assistant_msg_id,
                        "role": "assistant",
                        "delta": delta
                    }),
                );
                ev.correlation_id = Some(correlation_id);
                ev.recompute_hash();
                let _ = bus.send(BroadcastEvent {
                    seq_pk: 0,
                    event: ev,
                });
                seq += 1;
            }
        });

        let inv_req = ProviderInvocationRequest {
            provider_id: provider_id.to_string(),
            model: model.clone(),
            user_prompt: user_prompt.to_string(),
            compiled_context: compiled.clone(),
            max_tokens: Some(2048),
            temperature: None,
        };
        let response = adapter
            .invoke(&inv_req, &self.vault, Some(delta_tx))
            .await?;
        let _ = stream_task.await;

        let latest_session = self.storage.get_session(session_id).await?;
        let mut assistant_ev = EventEnvelope::new(
            session_id,
            target_branch,
            format!("adapter:{provider_id}"),
            provider_id,
            EventType::MessageCompleted,
            latest_session.logical_clock + 1,
            2,
            format!("workspace:assistant:{assistant_msg_id}"),
            serde_json::json!({
                "message_id": assistant_msg_id,
                "role": "assistant",
                "model_id": response.model_id,
                "parent_message_id": user_msg_id,
                "blocks": [{ "type": "markdown", "markdown": response.text }],
                "actual_input_tokens": response.actual_input_tokens,
                "actual_output_tokens": response.actual_output_tokens,
                "excluded_from_sync": false
            }),
        );
        assistant_ev.correlation_id = Some(correlation_id);
        assistant_ev.recompute_hash();
        self.ingest_event(assistant_ev).await?;

        let _ = self
            .storage
            .record_context_transfer(
                compiled.snapshot_id,
                session_id,
                "sessionmesh",
                provider_id,
                "official_api",
                "applied",
                true,
                None,
            )
            .await;

        let msgs = self
            .storage
            .list_messages(session_id, Some(target_branch), true)
            .await?;
        let user_msg = msgs
            .iter()
            .find(|m| m.message_id == user_msg_id)
            .cloned()
            .unwrap_or_else(|| Message {
                message_id: user_msg_id,
                session_id,
                branch_id: target_branch,
                parent_message_id: None,
                role: MessageRole::User,
                provider_id: provider_id.into(),
                model_id: model,
                origin_id: "workspace:user".into(),
                native_conversation_id: None,
                native_message_id: None,
                blocks: vec![ContentBlock::Markdown {
                    markdown: user_prompt.into(),
                }],
                plain_text: user_prompt.into(),
                content_hash: compute_sha256_hex(user_prompt.as_bytes()),
                logical_clock: latest_session.logical_clock,
                sequence: 1,
                excluded_from_sync: false,
                deleted: false,
                version: 1,
                actual_input_tokens: None,
                actual_output_tokens: None,
                metadata: serde_json::json!({}),
                created_at: Utc::now(),
                updated_at: Utc::now(),
            });
        let assistant_msg = msgs
            .iter()
            .find(|m| m.message_id == assistant_msg_id)
            .cloned()
            .ok_or_else(|| {
                CoreError::Storage(StorageError::NotFound(format!(
                    "assistant message {assistant_msg_id}"
                )))
            })?;

        Ok((user_msg, assistant_msg, response))
    }

    /// Store an artifact in content-addressable storage and record metadata in SQLite.
    pub async fn store_artifact(
        &self,
        session_id: Option<Uuid>,
        filename: &str,
        mime_type: &str,
        source_provider: &str,
        bytes: &[u8],
    ) -> Result<ArtifactRecord, CoreError> {
        let blob = self.artifacts.put(filename, mime_type, bytes)?;
        let record = self
            .storage
            .record_artifact(
                session_id,
                &blob.sanitized_filename,
                mime_type,
                &blob.content_hash,
                blob.size_bytes,
                blob.compressed,
                source_provider,
                &blob.storage_rel_path,
            )
            .await?;

        if let Some(sid) = session_id {
            if let Ok(sess) = self.storage.get_session(sid).await {
                let ev = EventEnvelope::new(
                    sid,
                    sess.active_branch_id,
                    "core:artifacts",
                    source_provider,
                    EventType::ArtifactCreated,
                    sess.logical_clock + 1,
                    1,
                    format!("artifact.created:{}", record.artifact_id),
                    serde_json::json!({
                        "artifact_id": record.artifact_id,
                        "filename": record.filename,
                        "mime_type": record.mime_type,
                        "content_hash": record.content_hash,
                        "size_bytes": record.size_bytes,
                        "deduplicated": blob.deduplicated
                    }),
                );
                let _ = self.ingest_event(ev).await;
            }
        }
        Ok(record)
    }

    pub async fn read_artifact_bytes(
        &self,
        artifact_id: Uuid,
    ) -> Result<(ArtifactRecord, Vec<u8>), CoreError> {
        let (rec, rel_path) = self.storage.get_artifact_with_path(artifact_id).await?;
        let data = self
            .artifacts
            .read_verified(&rel_path, &rec.content_hash, rec.compressed)?;
        Ok((rec, data))
    }

    /// Export a `.sessionmesh` portable archive with SHA-256 integrity verification and secret stripping.
    pub async fn export_session_archive(
        &self,
        session_id: Uuid,
    ) -> Result<PortableSessionArchive, CoreError> {
        let mut session = self.storage.get_session(session_id).await?;
        session.shared_instructions = redact_secrets(&session.shared_instructions);
        let branches = self.storage.list_branches(session_id).await?;
        let mut messages = self.storage.list_messages(session_id, None, true).await?;
        for m in &mut messages {
            m.plain_text = redact_secrets(&m.plain_text);
        }
        let raw_events = self.storage.list_events(session_id, None, 5000).await?;
        let mut events: Vec<EventEnvelope> = raw_events.into_iter().map(|(_, e, _, _)| e).collect();
        for ev in &mut events {
            ev.payload = sessionmesh_security::redact_json_value(&ev.payload);
            ev.recompute_hash();
        }
        let mut memory = self.storage.list_memory(Some(session_id), None).await?;
        for mem in &mut memory {
            mem.content = redact_secrets(&mem.content);
        }
        let checkpoints = self.storage.list_checkpoints(session_id).await?;

        let artifact_records = self.storage.list_artifacts(Some(session_id)).await?;
        let mut artifacts = Vec::with_capacity(artifact_records.len());
        for rec in artifact_records {
            if let Ok((meta, bytes)) = self.read_artifact_bytes(rec.artifact_id).await {
                artifacts.push(PortableArtifactBlob {
                    metadata: meta,
                    content_base64: BASE64.encode(&bytes),
                });
            }
        }

        let body_json = serde_json::to_vec(&serde_json::json!({
            "session": &session,
            "branches": &branches,
            "messages": &messages,
            "events": &events,
            "memory": &memory,
            "checkpoints": &checkpoints,
            "artifacts": &artifacts,
        }))
        .map_err(|e| CoreError::InvalidArchive(e.to_string()))?;

        let integrity_sha256 = compute_sha256_hex(&body_json);
        let manifest = PortableArchiveManifest {
            format: "sessionmesh-archive-v1".into(),
            protocol_version: USP_PROTOCOL_VERSION.into(),
            exported_at: Utc::now(),
            session_id,
            event_count: events.len(),
            message_count: messages.len(),
            artifact_count: artifacts.len(),
            secrets_stripped: true,
            integrity_sha256,
        };

        let _ = self
            .storage
            .write_audit_log(
                "user",
                "session.export",
                "session",
                Some(&session_id.to_string()),
                "allowed",
                serde_json::json!({
                    "events": manifest.event_count,
                    "messages": manifest.message_count,
                    "artifacts": manifest.artifact_count
                }),
            )
            .await;

        Ok(PortableSessionArchive {
            manifest,
            session,
            branches,
            messages,
            events,
            memory,
            checkpoints,
            artifacts,
        })
    }

    /// Validate and import a `.sessionmesh` archive into this local installation.
    pub async fn import_session_archive(
        &self,
        archive: PortableSessionArchive,
    ) -> Result<(Session, SessionBranch), CoreError> {
        if archive.manifest.format != "sessionmesh-archive-v1" {
            return Err(CoreError::InvalidArchive(format!(
                "unsupported archive format: {}",
                archive.manifest.format
            )));
        }
        if !archive.manifest.protocol_version.starts_with("1.") {
            return Err(CoreError::InvalidArchive(format!(
                "unsupported protocol version: {}",
                archive.manifest.protocol_version
            )));
        }

        // Verify SHA-256 integrity hash
        let body_json = serde_json::to_vec(&serde_json::json!({
            "session": &archive.session,
            "branches": &archive.branches,
            "messages": &archive.messages,
            "events": &archive.events,
            "memory": &archive.memory,
            "checkpoints": &archive.checkpoints,
            "artifacts": &archive.artifacts,
        }))
        .map_err(|e| CoreError::InvalidArchive(e.to_string()))?;
        let computed = compute_sha256_hex(&body_json);
        if computed != archive.manifest.integrity_sha256 {
            return Err(CoreError::InvalidArchive(format!(
                "integrity checksum mismatch (expected {}, computed {})",
                archive.manifest.integrity_sha256, computed
            )));
        }

        let (new_session, root_branch) = self
            .storage
            .create_session(
                &archive.session.title,
                &archive.session.description,
                &archive.session.shared_instructions,
                &archive.session.tags,
                Some(archive.session.privacy.clone()),
            )
            .await?;

        // Map original branch IDs -> new branch IDs
        let mut branch_map = std::collections::HashMap::new();
        for (idx, b) in archive.branches.iter().enumerate() {
            if idx == 0 || b.name == "main" {
                branch_map.insert(b.branch_id, root_branch.branch_id);
            } else {
                let nb = self
                    .storage
                    .create_branch(new_session.session_id, &b.name, root_branch.branch_id, None)
                    .await?;
                branch_map.insert(b.branch_id, nb.branch_id);
            }
        }

        // Replay messages into new session with fresh event IDs & preserved provenance
        for (i, msg) in archive.messages.iter().enumerate() {
            let target_branch = *branch_map
                .get(&msg.branch_id)
                .unwrap_or(&root_branch.branch_id);
            let ev = EventEnvelope::new(
                new_session.session_id,
                target_branch,
                format!("import:{}", msg.origin_id),
                msg.provider_id.clone(),
                EventType::MessageCreated,
                (i as u64) + 2,
                (i as u64) + 1,
                format!("import:{}:{}", new_session.session_id, msg.message_id),
                serde_json::json!({
                    "message_id": Uuid::now_v7(),
                    "role": msg.role.as_str(),
                    "model_id": msg.model_id,
                    "blocks": msg.blocks,
                    "excluded_from_sync": msg.excluded_from_sync
                }),
            );
            self.storage.ingest_event(&ev).await?;
        }

        // Import memory entries
        for mem in &archive.memory {
            self.storage
                .create_memory(
                    Some(new_session.session_id),
                    mem.project_key.as_deref(),
                    &mem.scope,
                    &mem.category,
                    &mem.title,
                    &mem.content,
                    &mem.source,
                    &mem.privacy_level,
                    mem.expires_at,
                )
                .await?;
        }

        // Import verified artifacts
        for art in &archive.artifacts {
            let decoded = BASE64
                .decode(&art.content_base64)
                .map_err(|e| CoreError::InvalidArchive(format!("bad artifact base64: {e}")))?;
            let actual_hash = compute_sha256_hex(&decoded);
            if actual_hash != art.metadata.content_hash {
                return Err(CoreError::InvalidArchive(format!(
                    "artifact `{}` hash mismatch",
                    art.metadata.filename
                )));
            }
            self.store_artifact(
                Some(new_session.session_id),
                &art.metadata.filename,
                &art.metadata.mime_type,
                &art.metadata.source_provider,
                &decoded,
            )
            .await?;
        }

        let _ = self
            .storage
            .write_audit_log(
                "user",
                "session.import",
                "session",
                Some(&new_session.session_id.to_string()),
                "allowed",
                serde_json::json!({
                    "imported_from": archive.session.session_id,
                    "messages": archive.messages.len(),
                    "artifacts": archive.artifacts.len()
                }),
            )
            .await;

        Ok((new_session, root_branch))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn full_workspace_multi_provider_and_portability_e2e() {
        let tmp1 = tempfile::tempdir().unwrap();
        let rt1 = SessionMeshRuntime::open(tmp1.path()).await.unwrap();
        let (sess, branch) = rt1
            .storage
            .create_session(
                "Cross-Provider E2E",
                "",
                "Be accurate",
                &["e2e".into()],
                None,
            )
            .await
            .unwrap();

        // Turn 1 with fixture-alpha
        let (_, a1, _) = rt1
            .workspace_send(
                sess.session_id,
                Some(branch.branch_id),
                "fixture-alpha",
                None,
                "Design a sync engine",
                None,
                true,
            )
            .await
            .unwrap();
        assert_eq!(a1.provider_id, "fixture-alpha");

        // Turn 2 switching to fixture-beta in the exact same universal session
        let (_, a2, _) = rt1
            .workspace_send(
                sess.session_id,
                Some(branch.branch_id),
                "fixture-beta",
                None,
                "Now review durability",
                None,
                true,
            )
            .await
            .unwrap();
        assert_eq!(a2.provider_id, "fixture-beta");
        assert!(a2.plain_text.contains("2 compiled context messages"));

        // Attach an artifact and fork a branch
        rt1.store_artifact(
            Some(sess.session_id),
            "spec.md",
            "text/markdown",
            "sessionmesh",
            b"# SessionMesh Spec",
        )
        .await
        .unwrap();
        rt1.storage
            .create_branch(
                sess.session_id,
                "alt-approach",
                branch.branch_id,
                Some(a1.message_id),
            )
            .await
            .unwrap();

        // Export archive and import into a completely separate runtime (Scenario E!)
        let archive = rt1.export_session_archive(sess.session_id).await.unwrap();
        assert!(archive.manifest.secrets_stripped);
        assert_eq!(archive.artifacts.len(), 1);

        let tmp2 = tempfile::tempdir().unwrap();
        let rt2 = SessionMeshRuntime::open(tmp2.path()).await.unwrap();
        let (imported_sess, imported_branch) = rt2.import_session_archive(archive).await.unwrap();
        let imported_msgs = rt2
            .storage
            .list_messages(
                imported_sess.session_id,
                Some(imported_branch.branch_id),
                true,
            )
            .await
            .unwrap();
        assert_eq!(imported_msgs.len(), 4);
        assert_eq!(
            rt2.storage
                .list_artifacts(Some(imported_sess.session_id))
                .await
                .unwrap()
                .len(),
            1
        );

        // Continue imported conversation using another provider
        let (_, a3, _) = rt2
            .workspace_send(
                imported_sess.session_id,
                Some(imported_branch.branch_id),
                "fixture-alpha",
                None,
                "Continue after import",
                None,
                true,
            )
            .await
            .unwrap();
        assert!(a3.plain_text.contains("4 compiled context messages"));
    }
}
