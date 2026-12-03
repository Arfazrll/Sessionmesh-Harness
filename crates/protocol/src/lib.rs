use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use thiserror::Error;
use uuid::Uuid;

pub const USP_PROTOCOL_VERSION: &str = "1.0.0";
pub const USP_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("unsupported protocol version: {0} (expected 1.x.y)")]
    UnsupportedProtocolVersion(String),
    #[error("invalid event field `{field}`: {reason}")]
    InvalidField { field: &'static str, reason: String },
    #[error("content hash mismatch: expected {expected}, got {actual}")]
    ContentHashMismatch { expected: String, actual: String },
    #[error("serialization error: {0}")]
    Serialization(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventType {
    #[serde(rename = "session.created")]
    SessionCreated,
    #[serde(rename = "session.updated")]
    SessionUpdated,
    #[serde(rename = "session.archived")]
    SessionArchived,
    #[serde(rename = "session.deleted")]
    SessionDeleted,
    #[serde(rename = "session.joined")]
    SessionJoined,
    #[serde(rename = "session.detached")]
    SessionDetached,
    #[serde(rename = "message.created")]
    MessageCreated,
    #[serde(rename = "message.delta")]
    MessageDelta,
    #[serde(rename = "message.completed")]
    MessageCompleted,
    #[serde(rename = "message.updated")]
    MessageUpdated,
    #[serde(rename = "message.deleted")]
    MessageDeleted,
    #[serde(rename = "message.regenerated")]
    MessageRegenerated,
    #[serde(rename = "context.compiled")]
    ContextCompiled,
    #[serde(rename = "context.applied")]
    ContextApplied,
    #[serde(rename = "artifact.created")]
    ArtifactCreated,
    #[serde(rename = "artifact.updated")]
    ArtifactUpdated,
    #[serde(rename = "memory.created")]
    MemoryCreated,
    #[serde(rename = "memory.updated")]
    MemoryUpdated,
    #[serde(rename = "branch.created")]
    BranchCreated,
    #[serde(rename = "branch.merged")]
    BranchMerged,
    #[serde(rename = "checkpoint.created")]
    CheckpointCreated,
    #[serde(rename = "provider.connected")]
    ProviderConnected,
    #[serde(rename = "provider.disconnected")]
    ProviderDisconnected,
    #[serde(rename = "sync.started")]
    SyncStarted,
    #[serde(rename = "sync.completed")]
    SyncCompleted,
    #[serde(rename = "sync.failed")]
    SyncFailed,
    #[serde(rename = "sync.conflict")]
    SyncConflict,
    #[serde(rename = "sync.acknowledged")]
    SyncAcknowledged,
}

impl EventType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::SessionCreated => "session.created",
            Self::SessionUpdated => "session.updated",
            Self::SessionArchived => "session.archived",
            Self::SessionDeleted => "session.deleted",
            Self::SessionJoined => "session.joined",
            Self::SessionDetached => "session.detached",
            Self::MessageCreated => "message.created",
            Self::MessageDelta => "message.delta",
            Self::MessageCompleted => "message.completed",
            Self::MessageUpdated => "message.updated",
            Self::MessageDeleted => "message.deleted",
            Self::MessageRegenerated => "message.regenerated",
            Self::ContextCompiled => "context.compiled",
            Self::ContextApplied => "context.applied",
            Self::ArtifactCreated => "artifact.created",
            Self::ArtifactUpdated => "artifact.updated",
            Self::MemoryCreated => "memory.created",
            Self::MemoryUpdated => "memory.updated",
            Self::BranchCreated => "branch.created",
            Self::BranchMerged => "branch.merged",
            Self::CheckpointCreated => "checkpoint.created",
            Self::ProviderConnected => "provider.connected",
            Self::ProviderDisconnected => "provider.disconnected",
            Self::SyncStarted => "sync.started",
            Self::SyncCompleted => "sync.completed",
            Self::SyncFailed => "sync.failed",
            Self::SyncConflict => "sync.conflict",
            Self::SyncAcknowledged => "sync.acknowledged",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventEnvelope {
    pub protocol_version: String,
    pub event_id: Uuid,
    pub session_id: Uuid,
    pub branch_id: Uuid,
    pub origin_id: String,
    pub provider_id: String,
    #[serde(default)]
    pub native_conversation_id: Option<String>,
    #[serde(default)]
    pub native_message_id: Option<String>,
    pub event_type: EventType,
    pub logical_clock: u64,
    pub sequence: u64,
    #[serde(default)]
    pub parent_event_ids: Vec<Uuid>,
    #[serde(default)]
    pub correlation_id: Option<Uuid>,
    pub idempotency_key: String,
    pub timestamp: DateTime<Utc>,
    pub payload: serde_json::Value,
    pub content_hash: String,
    pub schema_version: u32,
}

impl EventEnvelope {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        session_id: Uuid,
        branch_id: Uuid,
        origin_id: impl Into<String>,
        provider_id: impl Into<String>,
        event_type: EventType,
        logical_clock: u64,
        sequence: u64,
        idempotency_key: impl Into<String>,
        payload: serde_json::Value,
    ) -> Self {
        let content_hash = compute_event_content_hash(event_type, session_id, branch_id, &payload);
        Self {
            protocol_version: USP_PROTOCOL_VERSION.to_string(),
            event_id: Uuid::now_v7(),
            session_id,
            branch_id,
            origin_id: origin_id.into(),
            provider_id: provider_id.into(),
            native_conversation_id: None,
            native_message_id: None,
            event_type,
            logical_clock,
            sequence,
            parent_event_ids: Vec::new(),
            correlation_id: None,
            idempotency_key: idempotency_key.into(),
            timestamp: Utc::now(),
            payload,
            content_hash,
            schema_version: USP_SCHEMA_VERSION,
        }
    }

    pub fn recompute_hash(&mut self) {
        self.content_hash = compute_event_content_hash(
            self.event_type,
            self.session_id,
            self.branch_id,
            &self.payload,
        );
    }

    pub fn validate(&self, verify_hash: bool) -> Result<(), ProtocolError> {
        if !self.protocol_version.starts_with("1.") {
            return Err(ProtocolError::UnsupportedProtocolVersion(
                self.protocol_version.clone(),
            ));
        }
        if self.origin_id.trim().is_empty() || self.origin_id.len() > 128 {
            return Err(ProtocolError::InvalidField {
                field: "origin_id",
                reason: "must be 1..=128 non-empty chars".into(),
            });
        }
        if self.provider_id.trim().is_empty() || self.provider_id.len() > 64 {
            return Err(ProtocolError::InvalidField {
                field: "provider_id",
                reason: "must be 1..=64 non-empty chars".into(),
            });
        }
        if self.idempotency_key.trim().is_empty() || self.idempotency_key.len() > 256 {
            return Err(ProtocolError::InvalidField {
                field: "idempotency_key",
                reason: "must be 1..=256 non-empty chars".into(),
            });
        }
        if self.schema_version == 0 {
            return Err(ProtocolError::InvalidField {
                field: "schema_version",
                reason: "must be >= 1".into(),
            });
        }
        if !self.payload.is_object() {
            return Err(ProtocolError::InvalidField {
                field: "payload",
                reason: "must be a JSON object".into(),
            });
        }
        if verify_hash {
            let expected = compute_event_content_hash(
                self.event_type,
                self.session_id,
                self.branch_id,
                &self.payload,
            );
            if self.content_hash != expected {
                return Err(ProtocolError::ContentHashMismatch {
                    expected,
                    actual: self.content_hash.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn to_msgpack(&self) -> Result<Vec<u8>, ProtocolError> {
        rmp_serde::to_vec_named(self).map_err(|e| ProtocolError::Serialization(e.to_string()))
    }

    pub fn from_msgpack(bytes: &[u8]) -> Result<Self, ProtocolError> {
        rmp_serde::from_slice(bytes).map_err(|e| ProtocolError::Serialization(e.to_string()))
    }
}

pub fn compute_event_content_hash(
    event_type: EventType,
    session_id: Uuid,
    branch_id: Uuid,
    payload: &serde_json::Value,
) -> String {
    let canonical = canonicalize_json(payload);
    let mut hasher = Sha256::new();
    hasher.update(event_type.as_str().as_bytes());
    hasher.update(b"|");
    hasher.update(session_id.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(branch_id.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(canonical.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Deterministic canonical JSON stringification (sorted object keys).
pub fn canonicalize_json(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Object(map) => {
            let sorted: BTreeMap<&String, &serde_json::Value> = map.iter().collect();
            let mut parts = Vec::with_capacity(sorted.len());
            for (k, v) in sorted {
                let k_str = serde_json::to_string(k).unwrap_or_default();
                parts.push(format!("{}:{}", k_str, canonicalize_json(v)));
            }
            format!("{{{}}}", parts.join(","))
        }
        serde_json::Value::Array(arr) => {
            let parts: Vec<String> = arr.iter().map(canonicalize_json).collect();
            format!("[{}]", parts.join(","))
        }
        _ => serde_json::to_string(value).unwrap_or_default(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    User,
    Assistant,
    SystemInstruction,
    ToolCall,
    ToolResult,
}

impl MessageRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
            Self::SystemInstruction => "system_instruction",
            Self::ToolCall => "tool_call",
            Self::ToolResult => "tool_result",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "user" => Self::User,
            "assistant" => Self::Assistant,
            "system_instruction" => Self::SystemInstruction,
            "tool_call" => Self::ToolCall,
            "tool_result" => Self::ToolResult,
            _ => Self::User,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    Text {
        text: String,
    },
    Markdown {
        markdown: String,
    },
    Code {
        language: Option<String>,
        code: String,
    },
    StructuredData {
        mime_type: String,
        data: serde_json::Value,
    },
    ToolCall {
        call_id: String,
        name: String,
        arguments: serde_json::Value,
    },
    ToolResult {
        call_id: String,
        name: Option<String>,
        output: serde_json::Value,
        is_error: bool,
    },
    FileRef {
        filename: String,
        mime_type: String,
        artifact_id: Option<Uuid>,
        size_bytes: Option<u64>,
    },
    ImageRef {
        alt: Option<String>,
        mime_type: String,
        artifact_id: Option<Uuid>,
        url: Option<String>,
    },
    AudioRef {
        mime_type: String,
        artifact_id: Option<Uuid>,
        duration_ms: Option<u64>,
    },
    ArtifactRef {
        artifact_id: Uuid,
        filename: String,
        content_hash: String,
    },
}

impl ContentBlock {
    pub fn extract_text(&self) -> String {
        match self {
            Self::Text { text } => text.clone(),
            Self::Markdown { markdown } => markdown.clone(),
            Self::Code { language, code } => {
                let lang = language.as_deref().unwrap_or("");
                format!("```{lang}\n{code}\n```")
            }
            Self::StructuredData { data, .. } => {
                serde_json::to_string_pretty(data).unwrap_or_default()
            }
            Self::ToolCall {
                name, arguments, ..
            } => format!("[tool_call:{name}] {}", arguments),
            Self::ToolResult { output, .. } => format!("[tool_result] {}", output),
            Self::FileRef { filename, .. } => format!("[file:{filename}]"),
            Self::ImageRef { alt, .. } => {
                format!("[image:{}]", alt.as_deref().unwrap_or("attachment"))
            }
            Self::AudioRef { .. } => "[audio]".to_string(),
            Self::ArtifactRef {
                filename,
                artifact_id,
                ..
            } => format!("[artifact:{filename} ({artifact_id})]"),
        }
    }
}

pub fn blocks_to_plain_text(blocks: &[ContentBlock]) -> String {
    blocks
        .iter()
        .map(ContentBlock::extract_text)
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionPrivacySettings {
    #[serde(default)]
    pub sync_paused: bool,
    #[serde(default = "default_true")]
    pub allow_memory_sharing: bool,
    #[serde(default = "default_true")]
    pub allow_artifact_transfer: bool,
    #[serde(default)]
    pub allowed_providers: Vec<String>,
}

fn default_true() -> bool {
    true
}

impl Default for SessionPrivacySettings {
    fn default() -> Self {
        Self {
            sync_paused: false,
            allow_memory_sharing: true,
            allow_artifact_transfer: true,
            allowed_providers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub session_id: Uuid,
    pub title: String,
    pub description: String,
    pub active_branch_id: Uuid,
    pub status: String,
    pub shared_instructions: String,
    pub tags: Vec<String>,
    pub metadata: serde_json::Value,
    pub privacy: SessionPrivacySettings,
    pub version: u64,
    pub logical_clock: u64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionBranch {
    pub branch_id: Uuid,
    pub session_id: Uuid,
    pub name: String,
    pub parent_branch_id: Option<Uuid>,
    pub fork_message_id: Option<Uuid>,
    pub head_message_id: Option<Uuid>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub message_id: Uuid,
    pub session_id: Uuid,
    pub branch_id: Uuid,
    pub parent_message_id: Option<Uuid>,
    pub role: MessageRole,
    pub provider_id: String,
    pub model_id: Option<String>,
    pub origin_id: String,
    pub native_conversation_id: Option<String>,
    pub native_message_id: Option<String>,
    pub blocks: Vec<ContentBlock>,
    pub plain_text: String,
    pub content_hash: String,
    pub logical_clock: u64,
    pub sequence: u64,
    pub excluded_from_sync: bool,
    pub deleted: bool,
    pub version: u64,
    pub actual_input_tokens: Option<u64>,
    pub actual_output_tokens: Option<u64>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Browser,
    OfficialApi,
    LocalApi,
    Fixture,
}

impl ProviderKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::OfficialApi => "official_api",
            Self::LocalApi => "local_api",
            Self::Fixture => "fixture",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderCapabilities {
    pub transcript_capture: bool,
    pub user_message_capture: bool,
    pub assistant_message_capture: bool,
    pub streaming_capture: bool,
    pub native_conversation_identification: bool,
    pub native_message_identification: bool,
    pub context_preparation: bool,
    pub context_submission: bool,
    pub conversation_history_retrieval: bool,
    pub attachment_access: bool,
    pub artifact_transfer: bool,
    pub native_history_import: bool,
    pub native_history_mutation: bool,
    pub official_api_support: bool,
    pub offline_support: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderDescriptor {
    pub provider_id: String,
    pub display_name: String,
    pub kind: ProviderKind,
    pub enabled: bool,
    pub configured: bool,
    pub base_url: Option<String>,
    pub default_model: Option<String>,
    pub models: Vec<String>,
    pub capabilities: ProviderCapabilities,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationMapping {
    pub mapping_id: Uuid,
    pub session_id: Uuid,
    pub branch_id: Uuid,
    pub provider_id: String,
    pub native_conversation_id: String,
    pub native_url: Option<String>,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConnection {
    pub connection_id: Uuid,
    pub session_id: Uuid,
    pub branch_id: Uuid,
    pub provider_id: String,
    pub origin_id: String,
    pub status: String,
    pub last_heartbeat_at: DateTime<Utc>,
    pub health: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextPolicy {
    Full,
    Incremental,
    RecentMessages,
    Selective,
    Relevant,
    Summarized,
    Custom,
}

impl ContextPolicy {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Incremental => "incremental",
            Self::RecentMessages => "recent_messages",
            Self::Selective => "selective",
            Self::Relevant => "relevant",
            Self::Summarized => "summarized",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledMessage {
    pub message_id: Uuid,
    pub role: MessageRole,
    pub provider_id: String,
    pub model_id: Option<String>,
    pub content: String,
    pub estimated_tokens: u64,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContext {
    pub snapshot_id: Uuid,
    pub session_id: Uuid,
    pub branch_id: Uuid,
    pub target_provider: String,
    pub policy: ContextPolicy,
    pub revision_hash: String,
    pub shared_instructions: String,
    pub memory_snippets: Vec<String>,
    pub artifact_references: Vec<String>,
    pub included_messages: Vec<CompiledMessage>,
    pub excluded_message_ids: Vec<Uuid>,
    pub exclusion_reasons: BTreeMap<String, String>,
    pub summary_text: Option<String>,
    pub estimated_tokens: u64,
    pub actual_tokens: Option<u64>,
    pub token_budget: u64,
    pub truncated: bool,
    pub formatted_prompt: String,
    pub provider_payload: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextTransfer {
    pub transfer_id: Uuid,
    pub snapshot_id: Uuid,
    pub session_id: Uuid,
    pub source_provider: String,
    pub destination_provider: String,
    pub mode: String,
    pub status: String,
    pub authorized_by_user: bool,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub memory_id: Uuid,
    pub session_id: Option<Uuid>,
    pub project_key: Option<String>,
    pub scope: String,
    pub category: String,
    pub title: String,
    pub content: String,
    pub source: String,
    pub privacy_level: String,
    pub enabled: bool,
    pub version: u64,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactRecord {
    pub artifact_id: Uuid,
    pub filename: String,
    pub mime_type: String,
    pub content_hash: String,
    pub size_bytes: u64,
    pub compressed: bool,
    pub source_provider: String,
    pub version: u64,
    pub access_policy: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointRecord {
    pub checkpoint_id: Uuid,
    pub session_id: Uuid,
    pub branch_id: Uuid,
    pub label: String,
    pub description: String,
    pub event_seq_pk: i64,
    pub logical_clock: u64,
    pub head_message_id: Option<Uuid>,
    pub snapshot: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncConflict {
    pub conflict_id: Uuid,
    pub session_id: Uuid,
    pub branch_id: Uuid,
    pub event_a_id: Uuid,
    pub event_b_id: Uuid,
    pub reason: String,
    pub status: String,
    pub resolution: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncCursor {
    pub cursor_id: Uuid,
    pub session_id: Uuid,
    pub origin_id: String,
    pub last_seq_pk: i64,
    pub last_logical_clock: u64,
    pub last_event_id: Option<Uuid>,
    pub pending_count: u64,
    pub retry_count: u64,
    pub last_error: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestResult {
    pub event_id: Uuid,
    pub seq_pk: i64,
    pub duplicate: bool,
    pub logical_clock: u64,
    pub acknowledged_at: DateTime<Utc>,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortableArchiveManifest {
    pub format: String,
    pub protocol_version: String,
    pub exported_at: DateTime<Utc>,
    pub session_id: Uuid,
    pub event_count: usize,
    pub message_count: usize,
    pub artifact_count: usize,
    pub secrets_stripped: bool,
    pub integrity_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortableSessionArchive {
    pub manifest: PortableArchiveManifest,
    pub session: Session,
    pub branches: Vec<SessionBranch>,
    pub messages: Vec<Message>,
    pub events: Vec<EventEnvelope>,
    pub memory: Vec<MemoryEntry>,
    pub checkpoints: Vec<CheckpointRecord>,
    pub artifacts: Vec<PortableArtifactBlob>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortableArtifactBlob {
    pub metadata: ArtifactRecord,
    pub content_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub audit_id: Uuid,
    pub actor: String,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub outcome: String,
    pub details: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_envelope_validates_and_roundtrips_msgpack() {
        let session_id = Uuid::now_v7();
        let branch_id = Uuid::now_v7();
        let ev = EventEnvelope::new(
            session_id,
            branch_id,
            "ext:claude-1",
            "claude-web",
            EventType::MessageCreated,
            1,
            1,
            "idem-1",
            serde_json::json!({"role":"user","text":"hello"}),
        );
        ev.validate(true).expect("valid envelope");

        let packed = ev.to_msgpack().expect("msgpack encode");
        let unpacked = EventEnvelope::from_msgpack(&packed).expect("msgpack decode");
        assert_eq!(ev.event_id, unpacked.event_id);
        assert_eq!(ev.content_hash, unpacked.content_hash);
        unpacked.validate(true).expect("valid decoded envelope");
    }

    #[test]
    fn canonical_hash_is_key_order_independent() {
        let sid = Uuid::now_v7();
        let bid = Uuid::now_v7();
        let p1 = serde_json::json!({"b": 2, "a": 1, "nested": {"y": true, "x": false}});
        let p2 = serde_json::json!({"nested": {"x": false, "y": true}, "a": 1, "b": 2});
        assert_eq!(
            compute_event_content_hash(EventType::MessageCreated, sid, bid, &p1),
            compute_event_content_hash(EventType::MessageCreated, sid, bid, &p2)
        );
    }

    #[test]
    fn tampered_payload_fails_hash_validation() {
        let mut ev = EventEnvelope::new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            "origin",
            "claude-web",
            EventType::MessageCreated,
            1,
            1,
            "k1",
            serde_json::json!({"text":"original"}),
        );
        ev.payload = serde_json::json!({"text":"tampered"});
        assert!(matches!(
            ev.validate(true),
            Err(ProtocolError::ContentHashMismatch { .. })
        ));
    }
}
