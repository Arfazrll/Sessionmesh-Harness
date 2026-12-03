use axum::{
    body::Body,
    extract::{
        ws::{Message as WsMessage, WebSocket, WebSocketUpgrade},
        DefaultBodyLimit, Path, Query, State,
    },
    http::{header, HeaderMap, HeaderValue, Method, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use sessionmesh_context::CompileOptions;
use sessionmesh_core::{CoreError, SessionMeshRuntime};
use sessionmesh_protocol::{
    EventEnvelope, PortableSessionArchive, SessionPrivacySettings, USP_PROTOCOL_VERSION,
};
use sessionmesh_security::{constant_time_eq, OriginValidator};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;
use uuid::Uuid;

pub const MAX_BODY_BYTES: usize = 16 * 1024 * 1024; // 16 MiB
pub const MAX_WS_FRAME_BYTES: usize = 2 * 1024 * 1024; // 2 MiB

#[derive(Clone)]
pub struct ApiState {
    pub runtime: Arc<SessionMeshRuntime>,
    pub origin_validator: OriginValidator,
    pub rate_limiter: Arc<Mutex<RateLimiter>>,
}

pub struct RateLimiter {
    window: Duration,
    max_requests: u32,
    buckets: HashMap<String, (Instant, u32)>,
}

impl RateLimiter {
    pub fn new(window: Duration, max_requests: u32) -> Self {
        Self {
            window,
            max_requests,
            buckets: HashMap::new(),
        }
    }

    pub fn check(&mut self, key: &str) -> bool {
        let now = Instant::now();
        let entry = self.buckets.entry(key.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) > self.window {
            *entry = (now, 1);
            true
        } else if entry.1 < self.max_requests {
            entry.1 += 1;
            true
        } else {
            false
        }
    }
}

#[derive(Debug, Serialize)]
struct ApiErrorBody {
    error: String,
    code: String,
}

struct ApiError {
    status: StatusCode,
    code: String,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            status,
            code: code.into(),
            message: message.into(),
        }
    }
}

impl From<CoreError> for ApiError {
    fn from(err: CoreError) -> Self {
        match err {
            CoreError::Storage(sessionmesh_storage::StorageError::NotFound(m)) => {
                Self::new(StatusCode::NOT_FOUND, "not_found", m)
            }
            CoreError::SyncDenied(m) => Self::new(StatusCode::FORBIDDEN, "sync_denied", m),
            CoreError::Protocol(e) => {
                Self::new(StatusCode::BAD_REQUEST, "protocol_error", e.to_string())
            }
            CoreError::Security(e) => {
                Self::new(StatusCode::BAD_REQUEST, "security_error", e.to_string())
            }
            CoreError::InvalidArchive(m) => {
                Self::new(StatusCode::BAD_REQUEST, "invalid_archive", m)
            }
            CoreError::Artifact(e) => {
                Self::new(StatusCode::BAD_REQUEST, "artifact_error", e.to_string())
            }
            CoreError::Adapter(e) => {
                Self::new(StatusCode::BAD_GATEWAY, "adapter_error", e.to_string())
            }
            other => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                other.to_string(),
            ),
        }
    }
}

impl From<sessionmesh_storage::StorageError> for ApiError {
    fn from(err: sessionmesh_storage::StorageError) -> Self {
        CoreError::Storage(err).into()
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ApiErrorBody {
                error: self.message,
                code: self.code,
            }),
        )
            .into_response()
    }
}

pub fn build_router(
    runtime: Arc<SessionMeshRuntime>,
    origin_validator: OriginValidator,
    static_dir: Option<std::path::PathBuf>,
) -> Router {
    let state = ApiState {
        runtime,
        origin_validator: origin_validator.clone(),
        rate_limiter: Arc::new(Mutex::new(RateLimiter::new(Duration::from_secs(10), 600))),
    };

    let protected = Router::new()
        // Sessions
        .route("/sessions", get(list_sessions).post(create_session))
        .route(
            "/sessions/{id}",
            get(get_session)
                .patch(update_session)
                .delete(delete_session),
        )
        .route("/sessions/{id}/clone", post(clone_session))
        .route("/sessions/{id}/messages", get(list_messages))
        .route("/messages/{id}/privacy", patch(update_message_privacy))
        .route("/messages/search", get(search_messages))
        // Branches & Checkpoints
        .route(
            "/sessions/{id}/branches",
            get(list_branches).post(create_branch),
        )
        .route(
            "/sessions/{id}/checkpoints",
            get(list_checkpoints).post(create_checkpoint),
        )
        .route("/checkpoints/{id}/restore", post(restore_checkpoint))
        // Providers & Mappings
        .route("/providers", get(list_providers))
        .route(
            "/providers/{id}/credentials",
            post(set_provider_credential).delete(delete_provider_credential),
        )
        .route("/providers/{id}/negotiate", post(negotiate_provider))
        .route("/connections", get(list_all_connections))
        .route("/sessions/{id}/connect", post(connect_provider))
        .route("/sessions/{id}/disconnect", post(disconnect_provider))
        .route("/sessions/{id}/mappings", get(list_mappings))
        // Events & Sync
        .route("/events", post(ingest_event))
        .route("/events/recent", get(list_recent_events))
        .route("/sessions/{id}/events", get(list_session_events))
        .route("/sync/status", get(sync_status))
        .route("/sync/pause", post(set_sync_pause))
        .route("/sync/conflicts", get(list_conflicts))
        // Context Compiler & Handoff
        .route("/sessions/{id}/context/compile", post(compile_context))
        .route("/sessions/{id}/context/handoff", post(record_handoff))
        .route("/context/transfers", get(list_context_transfers))
        // Universal Workspace Execution & Parallel Compare
        .route("/sessions/{id}/workspace/send", post(workspace_send))
        .route("/sessions/{id}/workspace/compare", post(workspace_compare))
        // Shared Memory
        .route("/memory", get(list_memory).post(create_memory))
        .route("/memory/search", get(search_memory))
        .route("/memory/{id}", patch(update_memory).delete(delete_memory))
        // Artifacts
        .route("/artifacts", get(list_artifacts).post(upload_artifact))
        .route("/artifacts/{id}/content", get(download_artifact))
        // Portability (.sessionmesh)
        .route("/sessions/{id}/export", get(export_session))
        .route("/sessions/import", post(import_session))
        // Security, Audit, Settings
        .route("/audit-logs", get(list_audit_logs))
        .route("/security/redact-preview", post(redact_preview))
        .route("/security/rotate-key", post(rotate_vault_key))
        .route("/settings", get(get_settings).patch(update_settings))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth_and_origin_mw,
        ));

    let ws_route = Router::new()
        .route("/ws", get(ws_handler))
        .with_state(state.clone());

    let api_v1 = Router::new()
        .route("/health", get(health_handler))
        .route("/openapi.json", get(openapi_spec))
        .merge(protected)
        .merge(ws_route)
        .with_state(state.clone());

    let validator_for_cors = origin_validator;
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin, _| {
            origin
                .to_str()
                .map(|o| validator_for_cors.validate(Some(o)).is_ok())
                .unwrap_or(false)
        }))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::HeaderName::from_static("x-usp-version"),
        ]);

    let mut app = Router::new()
        .nest("/api/v1", api_v1)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(cors)
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; connect-src 'self' ws: wss: http://127.0.0.1:* http://localhost:*; img-src 'self' data: blob:;",
            ),
        ));

    if let Some(dir) = static_dir {
        if dir.exists() {
            app = app.fallback_service(ServeDir::new(dir));
        }
    }

    app
}

pub async fn serve(
    runtime: Arc<SessionMeshRuntime>,
    host: &str,
    port: u16,
    static_dir: Option<std::path::PathBuf>,
) -> std::io::Result<()> {
    let validator = OriginValidator::default_local(port);
    let router = build_router(runtime, validator, static_dir);
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("SessionMesh API listening on http://{addr}/api/v1");
    axum::serve(listener, router).await
}

async fn auth_and_origin_mw(
    State(state): State<ApiState>,
    req: Request<Body>,
    next: Next,
) -> Result<Response, ApiError> {
    if req.method() == Method::OPTIONS {
        return Ok(next.run(req).await);
    }

    // Origin validation
    let origin = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok());
    if let Err(e) = state.origin_validator.validate(origin) {
        let _ = state
            .runtime
            .storage
            .write_audit_log(
                "http",
                "origin.check",
                "api",
                None,
                "denied",
                serde_json::json!({ "origin": origin }),
            )
            .await;
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "invalid_origin",
            e.to_string(),
        ));
    }

    // Rate limiting
    let rate_key = origin.unwrap_or("local-client");
    {
        let mut limiter = state.rate_limiter.lock().unwrap();
        if !limiter.check(rate_key) {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "Too many requests",
            ));
        }
    }

    // Bearer authentication
    let expected_token = state.runtime.auth_token().map_err(ApiError::from)?;
    let supplied = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "));

    match supplied {
        Some(tok) if constant_time_eq(tok, &expected_token) => Ok(next.run(req).await),
        _ => {
            let _ = state
                .runtime
                .storage
                .write_audit_log(
                    "http",
                    "auth.check",
                    "api",
                    Some(req.uri().path()),
                    "denied",
                    serde_json::json!({ "reason": "missing_or_invalid_bearer_token" }),
                )
                .await;
            Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Valid Authorization: Bearer <token> header required",
            ))
        }
    }
}

// ---- Handlers ----

async fn health_handler(
    State(state): State<ApiState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let h = state.runtime.health().await?;
    Ok(Json(serde_json::to_value(h).unwrap()))
}

#[derive(Deserialize)]
struct ListSessionsQuery {
    status: Option<String>,
    q: Option<String>,
}

async fn list_sessions(
    State(state): State<ApiState>,
    Query(q): Query<ListSessionsQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let sessions = state
        .runtime
        .storage
        .list_sessions(q.status.as_deref(), q.q.as_deref())
        .await?;
    Ok(Json(serde_json::json!({ "sessions": sessions })))
}

#[derive(Deserialize)]
struct CreateSessionReq {
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    shared_instructions: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    privacy: Option<SessionPrivacySettings>,
}

async fn create_session(
    State(state): State<ApiState>,
    Json(req): Json<CreateSessionReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    if req.title.trim().is_empty() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_input",
            "title must not be empty",
        ));
    }
    let (session, branch) = state
        .runtime
        .storage
        .create_session(
            req.title.trim(),
            &req.description,
            &req.shared_instructions,
            &req.tags,
            req.privacy,
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "session": session, "branch": branch })),
    ))
}

async fn get_session(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let session = state.runtime.storage.get_session(id).await?;
    let branches = state.runtime.storage.list_branches(id).await?;
    let connections = state.runtime.storage.list_connections(Some(id)).await?;
    let mappings = state.runtime.storage.list_mappings(id).await?;
    Ok(Json(serde_json::json!({
        "session": session,
        "branches": branches,
        "connections": connections,
        "mappings": mappings
    })))
}

#[derive(Deserialize)]
struct UpdateSessionReq {
    title: Option<String>,
    description: Option<String>,
    shared_instructions: Option<String>,
    tags: Option<Vec<String>>,
    status: Option<String>,
    privacy: Option<SessionPrivacySettings>,
    active_branch_id: Option<Uuid>,
}

async fn update_session(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateSessionReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let updated = state
        .runtime
        .storage
        .update_session(
            id,
            req.title.as_deref(),
            req.description.as_deref(),
            req.shared_instructions.as_deref(),
            req.tags.as_deref(),
            req.status.as_deref(),
            req.privacy.as_ref(),
            req.active_branch_id,
        )
        .await?;
    Ok(Json(serde_json::json!({ "session": updated })))
}

async fn delete_session(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.runtime.storage.delete_session(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn clone_session(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    let mut archive = state.runtime.export_session_archive(id).await?;
    archive.session.title = format!("{} (Clone)", archive.session.title);
    // Recompute integrity after renaming clone title
    let body_json = serde_json::to_vec(&serde_json::json!({
        "session": &archive.session,
        "branches": &archive.branches,
        "messages": &archive.messages,
        "events": &archive.events,
        "memory": &archive.memory,
        "checkpoints": &archive.checkpoints,
        "artifacts": &archive.artifacts,
    }))
    .unwrap();
    archive.manifest.integrity_sha256 = sessionmesh_protocol::compute_sha256_hex(&body_json);
    let (session, branch) = state.runtime.import_session_archive(archive).await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "session": session, "branch": branch })),
    ))
}

#[derive(Deserialize)]
struct ListMessagesQuery {
    branch_id: Option<Uuid>,
    #[serde(default = "default_true")]
    include_excluded: bool,
}
fn default_true() -> bool {
    true
}

async fn list_messages(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Query(q): Query<ListMessagesQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let msgs = state
        .runtime
        .storage
        .list_messages(id, q.branch_id, q.include_excluded)
        .await?;
    Ok(Json(serde_json::json!({ "messages": msgs })))
}

#[derive(Deserialize)]
struct MessagePrivacyReq {
    excluded_from_sync: bool,
}

async fn update_message_privacy(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Json(req): Json<MessagePrivacyReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state
        .runtime
        .storage
        .set_message_excluded(id, req.excluded_from_sync)
        .await?;
    Ok(Json(serde_json::json!({
        "message_id": id,
        "excluded_from_sync": req.excluded_from_sync
    })))
}

#[derive(Deserialize)]
struct SearchMessagesQuery {
    q: String,
    session_id: Option<Uuid>,
    #[serde(default = "default_limit")]
    limit: i64,
}
fn default_limit() -> i64 {
    50
}

async fn search_messages(
    State(state): State<ApiState>,
    Query(q): Query<SearchMessagesQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let msgs = state
        .runtime
        .storage
        .search_messages(&q.q, q.session_id, q.limit)
        .await?;
    Ok(Json(serde_json::json!({ "messages": msgs })))
}

async fn list_branches(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let branches = state.runtime.storage.list_branches(id).await?;
    Ok(Json(serde_json::json!({ "branches": branches })))
}

#[derive(Deserialize)]
struct CreateBranchReq {
    name: String,
    parent_branch_id: Option<Uuid>,
    fork_message_id: Option<Uuid>,
}

async fn create_branch(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateBranchReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    let sess = state.runtime.storage.get_session(id).await?;
    let parent = req.parent_branch_id.unwrap_or(sess.active_branch_id);
    let branch = state
        .runtime
        .storage
        .create_branch(id, &req.name, parent, req.fork_message_id)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "branch": branch })),
    ))
}

async fn list_checkpoints(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let checkpoints = state.runtime.storage.list_checkpoints(id).await?;
    Ok(Json(serde_json::json!({ "checkpoints": checkpoints })))
}

#[derive(Deserialize)]
struct CreateCheckpointReq {
    label: String,
    #[serde(default)]
    description: String,
    branch_id: Option<Uuid>,
}

async fn create_checkpoint(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateCheckpointReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    let sess = state.runtime.storage.get_session(id).await?;
    let branch = req.branch_id.unwrap_or(sess.active_branch_id);
    let cp = state
        .runtime
        .storage
        .create_checkpoint(id, branch, &req.label, &req.description)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "checkpoint": cp })),
    ))
}

async fn restore_checkpoint(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let branch = state.runtime.storage.restore_checkpoint(id).await?;
    Ok(Json(serde_json::json!({ "branch": branch })))
}

async fn list_providers(
    State(state): State<ApiState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let providers = state.runtime.list_providers().await?;
    Ok(Json(serde_json::json!({ "providers": providers })))
}

#[derive(Deserialize)]
struct SetCredentialReq {
    secret_value: String,
    #[serde(default)]
    base_url: Option<String>,
}

async fn set_provider_credential(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    Json(req): Json<SetCredentialReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let key_name = match id.as_str() {
        "openai-api" => "openai_api_key",
        "anthropic-api" => "anthropic_api_key",
        "gemini-api" => "gemini_api_key",
        "github-models-api" => "github_models_token",
        "openai-compatible" => "openai_compat_api_key",
        _ => {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "unsupported_provider",
                "Provider does not accept API keys",
            ))
        }
    };
    if !req.secret_value.trim().is_empty() {
        state
            .runtime
            .vault
            .set_secret(key_name, req.secret_value.trim())
            .map_err(CoreError::Security)?;
    }
    if let Some(url) = req.base_url {
        if id == "openai-compatible" {
            state
                .runtime
                .vault
                .set_secret("openai_compat_base_url", url.trim())
                .map_err(CoreError::Security)?;
        } else if id == "ollama" {
            state
                .runtime
                .vault
                .set_secret("ollama_base_url", url.trim())
                .map_err(CoreError::Security)?;
        }
    }
    let _ = state
        .runtime
        .storage
        .write_audit_log(
            "user",
            "provider.credential_set",
            "provider",
            Some(&id),
            "allowed",
            serde_json::json!({ "key_name": key_name }),
        )
        .await;
    Ok(Json(
        serde_json::json!({ "provider_id": id, "configured": true }),
    ))
}

async fn delete_provider_credential(
    State(state): State<ApiState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let key_name = match id.as_str() {
        "openai-api" => "openai_api_key",
        "anthropic-api" => "anthropic_api_key",
        "gemini-api" => "gemini_api_key",
        "github-models-api" => "github_models_token",
        "openai-compatible" => "openai_compat_api_key",
        _ => {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "unsupported_provider",
                "Unknown credential key",
            ))
        }
    };
    state
        .runtime
        .vault
        .delete_secret(key_name)
        .map_err(CoreError::Security)?;
    Ok(Json(
        serde_json::json!({ "provider_id": id, "configured": false }),
    ))
}

#[derive(Deserialize)]
struct NegotiateReq {
    required: Vec<String>,
}

async fn negotiate_provider(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    Json(req): Json<NegotiateReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let refs: Vec<&str> = req.required.iter().map(|s| s.as_str()).collect();
    let res = state.runtime.negotiate_provider(&id, &refs)?;
    Ok(Json(serde_json::to_value(res).unwrap()))
}

async fn list_all_connections(
    State(state): State<ApiState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let connections = state.runtime.storage.list_connections(None).await?;
    Ok(Json(serde_json::json!({ "connections": connections })))
}

#[derive(Deserialize)]
struct ConnectProviderReq {
    provider_id: String,
    origin_id: String,
    branch_id: Option<Uuid>,
    native_conversation_id: Option<String>,
    native_url: Option<String>,
}

async fn connect_provider(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Json(req): Json<ConnectProviderReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let sess = state.runtime.storage.get_session(id).await?;
    let branch_id = req.branch_id.unwrap_or(sess.active_branch_id);
    let (conn, mapping) = state
        .runtime
        .storage
        .connect_provider(
            id,
            branch_id,
            &req.provider_id,
            &req.origin_id,
            req.native_conversation_id.as_deref(),
            req.native_url.as_deref(),
        )
        .await?;
    let ev = EventEnvelope::new(
        id,
        branch_id,
        req.origin_id,
        req.provider_id,
        sessionmesh_protocol::EventType::ProviderConnected,
        sess.logical_clock + 1,
        1,
        format!("provider.connected:{}", conn.connection_id),
        serde_json::json!({
            "connection_id": conn.connection_id,
            "native_conversation_id": req.native_conversation_id
        }),
    );
    let _ = state.runtime.ingest_event(ev).await;
    Ok(Json(serde_json::json!({
        "connection": conn,
        "mapping": mapping
    })))
}

#[derive(Deserialize)]
struct DisconnectProviderReq {
    provider_id: String,
    origin_id: Option<String>,
}

async fn disconnect_provider(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Json(req): Json<DisconnectProviderReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state
        .runtime
        .storage
        .disconnect_provider(id, &req.provider_id, req.origin_id.as_deref())
        .await?;
    let _ = state
        .runtime
        .storage
        .write_audit_log(
            "user",
            "provider.disconnect",
            "session",
            Some(&id.to_string()),
            "allowed",
            serde_json::json!({ "provider_id": req.provider_id }),
        )
        .await;
    Ok(Json(serde_json::json!({
        "session_id": id,
        "provider_id": req.provider_id,
        "status": "disconnected"
    })))
}

async fn list_mappings(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let mappings = state.runtime.storage.list_mappings(id).await?;
    Ok(Json(serde_json::json!({ "mappings": mappings })))
}

async fn ingest_event(
    State(state): State<ApiState>,
    Json(mut event): Json<EventEnvelope>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if event.content_hash.trim().is_empty() {
        event.recompute_hash();
    }
    let res = state.runtime.ingest_event(event).await?;
    Ok(Json(serde_json::to_value(res).unwrap()))
}

#[derive(Deserialize)]
struct EventsQuery {
    after_seq_pk: Option<i64>,
    #[serde(default = "default_events_limit")]
    limit: i64,
}
fn default_events_limit() -> i64 {
    200
}

async fn list_session_events(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Query(q): Query<EventsQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let rows = state
        .runtime
        .storage
        .list_events(id, q.after_seq_pk, q.limit)
        .await?;
    let items: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|(seq_pk, event, delivery_status, latency_ms)| {
            serde_json::json!({
                "seq_pk": seq_pk,
                "delivery_status": delivery_status,
                "latency_ms": latency_ms,
                "event": event
            })
        })
        .collect();
    Ok(Json(serde_json::json!({ "events": items })))
}

async fn list_recent_events(
    State(state): State<ApiState>,
    Query(q): Query<EventsQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let rows = state
        .runtime
        .storage
        .list_recent_events_global(q.limit)
        .await?;
    let items: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|(seq_pk, event, delivery_status, latency_ms)| {
            serde_json::json!({
                "seq_pk": seq_pk,
                "delivery_status": delivery_status,
                "latency_ms": latency_ms,
                "event": event
            })
        })
        .collect();
    Ok(Json(serde_json::json!({ "events": items })))
}

async fn sync_status(State(state): State<ApiState>) -> Result<Json<serde_json::Value>, ApiError> {
    let cursors = state.runtime.storage.list_sync_cursors(None).await?;
    let conflicts = state.runtime.storage.list_conflicts(None).await?;
    let dead_letters = state.runtime.dead_letters.read().await.clone();
    let paused = *state.runtime.global_sync_paused.read().await;
    Ok(Json(serde_json::json!({
        "sync_globally_paused": paused,
        "cursors": cursors,
        "conflicts": conflicts,
        "dead_letters": dead_letters
    })))
}

#[derive(Deserialize)]
struct PauseSyncReq {
    paused: bool,
}

async fn set_sync_pause(
    State(state): State<ApiState>,
    Json(req): Json<PauseSyncReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state.runtime.set_global_sync_paused(req.paused).await;
    Ok(Json(
        serde_json::json!({ "sync_globally_paused": req.paused }),
    ))
}

async fn list_conflicts(
    State(state): State<ApiState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let conflicts = state.runtime.storage.list_conflicts(None).await?;
    Ok(Json(serde_json::json!({ "conflicts": conflicts })))
}

#[derive(Deserialize)]
struct CompileContextReq {
    branch_id: Option<Uuid>,
    #[serde(flatten)]
    options: CompileOptions,
}

async fn compile_context(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Json(req): Json<CompileContextReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let compiled = state
        .runtime
        .compile_context(id, req.branch_id, req.options)
        .await?;
    Ok(Json(serde_json::to_value(compiled).unwrap()))
}

#[derive(Deserialize)]
struct RecordHandoffReq {
    snapshot_id: Uuid,
    source_provider: String,
    destination_provider: String,
    mode: String,
    authorized_by_user: bool,
}

async fn record_handoff(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Json(req): Json<RecordHandoffReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let transfer = state
        .runtime
        .record_handoff(
            req.snapshot_id,
            id,
            &req.source_provider,
            &req.destination_provider,
            &req.mode,
            req.authorized_by_user,
        )
        .await?;
    Ok(Json(serde_json::json!({ "transfer": transfer })))
}

#[derive(Deserialize)]
struct TransfersQuery {
    session_id: Option<Uuid>,
}

async fn list_context_transfers(
    State(state): State<ApiState>,
    Query(q): Query<TransfersQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let transfers = state
        .runtime
        .storage
        .list_context_transfers(q.session_id)
        .await?;
    Ok(Json(serde_json::json!({ "transfers": transfers })))
}

#[derive(Deserialize)]
struct WorkspaceSendReq {
    provider_id: String,
    model: Option<String>,
    branch_id: Option<Uuid>,
    prompt: String,
    compile_options: Option<CompileOptions>,
}

async fn workspace_send(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Json(req): Json<WorkspaceSendReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (user_msg, assistant_msg, resp) = state
        .runtime
        .workspace_send(
            id,
            req.branch_id,
            &req.provider_id,
            req.model,
            &req.prompt,
            req.compile_options,
            true,
        )
        .await?;
    Ok(Json(serde_json::json!({
        "user_message": user_msg,
        "assistant_message": assistant_msg,
        "provider_response": resp
    })))
}

#[derive(Deserialize)]
struct CompareTarget {
    provider_id: String,
    model: Option<String>,
}

#[derive(Deserialize)]
struct WorkspaceCompareReq {
    targets: Vec<CompareTarget>,
    branch_id: Option<Uuid>,
    prompt: String,
}

async fn workspace_compare(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Json(req): Json<WorkspaceCompareReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if req.targets.is_empty() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_input",
            "at least one target provider is required",
        ));
    }
    let mut results = Vec::new();
    for (idx, target) in req.targets.into_iter().enumerate() {
        let res = state
            .runtime
            .workspace_send(
                id,
                req.branch_id,
                &target.provider_id,
                target.model,
                &req.prompt,
                None,
                idx == 0, // record the user prompt once
            )
            .await;
        match res {
            Ok((_, assistant_msg, prov_resp)) => results.push(serde_json::json!({
                "provider_id": target.provider_id,
                "ok": true,
                "assistant_message": assistant_msg,
                "provider_response": prov_resp
            })),
            Err(e) => results.push(serde_json::json!({
                "provider_id": target.provider_id,
                "ok": false,
                "error": e.to_string()
            })),
        }
    }
    Ok(Json(serde_json::json!({ "results": results })))
}

#[derive(Deserialize)]
struct MemoryQuery {
    session_id: Option<Uuid>,
    scope: Option<String>,
}

async fn list_memory(
    State(state): State<ApiState>,
    Query(q): Query<MemoryQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let entries = state
        .runtime
        .storage
        .list_memory(q.session_id, q.scope.as_deref())
        .await?;
    Ok(Json(serde_json::json!({ "memory": entries })))
}

#[derive(Deserialize)]
struct CreateMemoryReq {
    session_id: Option<Uuid>,
    project_key: Option<String>,
    #[serde(default = "default_scope")]
    scope: String,
    #[serde(default = "default_category")]
    category: String,
    title: String,
    content: String,
    #[serde(default = "default_source")]
    source: String,
    #[serde(default = "default_privacy")]
    privacy_level: String,
}
fn default_scope() -> String {
    "session".into()
}
fn default_category() -> String {
    "fact".into()
}
fn default_source() -> String {
    "user".into()
}
fn default_privacy() -> String {
    "shared".into()
}

async fn create_memory(
    State(state): State<ApiState>,
    Json(req): Json<CreateMemoryReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    let entry = state
        .runtime
        .storage
        .create_memory(
            req.session_id,
            req.project_key.as_deref(),
            &req.scope,
            &req.category,
            &req.title,
            &req.content,
            &req.source,
            &req.privacy_level,
            None,
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "memory": entry })),
    ))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
}

async fn search_memory(
    State(state): State<ApiState>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let entries = state.runtime.storage.search_memory_fts(&q.q).await?;
    Ok(Json(serde_json::json!({ "memory": entries })))
}

#[derive(Deserialize)]
struct UpdateMemoryReq {
    title: Option<String>,
    content: Option<String>,
    enabled: Option<bool>,
    privacy_level: Option<String>,
}

async fn update_memory(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateMemoryReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let entry = state
        .runtime
        .storage
        .update_memory(
            id,
            req.title.as_deref(),
            req.content.as_deref(),
            req.enabled,
            req.privacy_level.as_deref(),
        )
        .await?;
    Ok(Json(serde_json::json!({ "memory": entry })))
}

async fn delete_memory(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.runtime.storage.delete_memory(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ArtifactsQuery {
    session_id: Option<Uuid>,
}

async fn list_artifacts(
    State(state): State<ApiState>,
    Query(q): Query<ArtifactsQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let artifacts = state.runtime.storage.list_artifacts(q.session_id).await?;
    let total_disk_bytes = state.runtime.artifacts.total_disk_bytes().unwrap_or(0);
    Ok(Json(serde_json::json!({
        "artifacts": artifacts,
        "total_disk_bytes": total_disk_bytes
    })))
}

#[derive(Deserialize)]
struct UploadArtifactReq {
    session_id: Option<Uuid>,
    filename: String,
    mime_type: String,
    #[serde(default = "default_source")]
    source_provider: String,
    content_base64: String,
}

async fn upload_artifact(
    State(state): State<ApiState>,
    Json(req): Json<UploadArtifactReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    let bytes = BASE64
        .decode(&req.content_base64)
        .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "invalid_base64", e.to_string()))?;
    let rec = state
        .runtime
        .store_artifact(
            req.session_id,
            &req.filename,
            &req.mime_type,
            &req.source_provider,
            &bytes,
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "artifact": rec })),
    ))
}

async fn download_artifact(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let (rec, bytes) = state.runtime.read_artifact_bytes(id).await?;
    let mut resp = bytes.into_response();
    if let Ok(ct) = HeaderValue::from_str(&rec.mime_type) {
        resp.headers_mut().insert(header::CONTENT_TYPE, ct);
    }
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", rec.filename)) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, cd);
    }
    Ok(resp)
}

async fn export_session(
    State(state): State<ApiState>,
    Path(id): Path<Uuid>,
) -> Result<Json<PortableSessionArchive>, ApiError> {
    let archive = state.runtime.export_session_archive(id).await?;
    Ok(Json(archive))
}

async fn import_session(
    State(state): State<ApiState>,
    Json(archive): Json<PortableSessionArchive>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    let (session, branch) = state.runtime.import_session_archive(archive).await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "session": session, "branch": branch })),
    ))
}

async fn list_audit_logs(
    State(state): State<ApiState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let logs = state.runtime.storage.list_audit_logs(200).await?;
    Ok(Json(serde_json::json!({ "audit_logs": logs })))
}

#[derive(Deserialize)]
struct RedactReq {
    text: String,
}

async fn redact_preview(Json(req): Json<RedactReq>) -> Json<serde_json::Value> {
    let redacted = sessionmesh_security::redact_secrets(&req.text);
    Json(serde_json::json!({
        "redacted": redacted,
        "changed": redacted != req.text
    }))
}

async fn rotate_vault_key(
    State(state): State<ApiState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state
        .runtime
        .vault
        .rotate_vault_key()
        .map_err(CoreError::Security)?;
    let _ = state
        .runtime
        .storage
        .write_audit_log(
            "user",
            "security.rotate_vault_key",
            "vault",
            None,
            "allowed",
            serde_json::json!({}),
        )
        .await;
    Ok(Json(serde_json::json!({ "rotated": true })))
}

async fn get_settings(State(state): State<ApiState>) -> Result<Json<serde_json::Value>, ApiError> {
    let settings = state.runtime.storage.get_all_settings().await?;
    Ok(Json(serde_json::json!({ "settings": settings })))
}

async fn update_settings(
    State(state): State<ApiState>,
    Json(map): Json<HashMap<String, serde_json::Value>>,
) -> Result<Json<serde_json::Value>, ApiError> {
    for (k, v) in map {
        state.runtime.storage.set_setting(&k, &v).await?;
    }
    let all = state.runtime.storage.get_all_settings().await?;
    Ok(Json(serde_json::json!({ "settings": all })))
}

// ---- Authenticated WebSocket with Cursor Replay & Heartbeat ----

#[derive(Deserialize)]
struct WsQuery {
    token: Option<String>,
    session_id: Option<Uuid>,
    after_seq_pk: Option<i64>,
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<ApiState>,
    headers: HeaderMap,
    Query(q): Query<WsQuery>,
) -> Result<Response, ApiError> {
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    if let Err(e) = state.origin_validator.validate(origin) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "invalid_origin",
            e.to_string(),
        ));
    }

    let expected = state.runtime.auth_token().map_err(ApiError::from)?;
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(str::to_string)
        .or(q.token);

    match bearer {
        Some(ref t) if constant_time_eq(t, &expected) => {}
        _ => {
            return Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Valid token required for WebSocket connection",
            ));
        }
    }

    Ok(ws
        .max_message_size(MAX_WS_FRAME_BYTES)
        .on_upgrade(move |socket| {
            handle_ws_connection(socket, state, q.session_id, q.after_seq_pk)
        }))
}

async fn handle_ws_connection(
    socket: WebSocket,
    state: ApiState,
    initial_session_id: Option<Uuid>,
    after_seq_pk: Option<i64>,
) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = state.runtime.subscribe();
    let mut subscribed_session = initial_session_id;

    let hello = serde_json::json!({
        "type": "welcome",
        "protocol_version": USP_PROTOCOL_VERSION,
        "session_id": subscribed_session
    });
    if sender
        .send(WsMessage::Text(hello.to_string().into()))
        .await
        .is_err()
    {
        return;
    }

    // Cursor-based replay on connect/reconnect
    if let Some(sid) = subscribed_session {
        if let Ok(missed) = state
            .runtime
            .storage
            .list_events(sid, after_seq_pk, 500)
            .await
        {
            for (seq_pk, event, _, _) in missed {
                let frame = serde_json::json!({
                    "type": "event",
                    "replay": true,
                    "seq_pk": seq_pk,
                    "event": event
                });
                if sender
                    .send(WsMessage::Text(frame.to_string().into()))
                    .await
                    .is_err()
                {
                    return;
                }
            }
        }
    }

    let mut heartbeat = tokio::time::interval(Duration::from_secs(20));

    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                let ping = serde_json::json!({ "type": "heartbeat", "ts": chrono::Utc::now() });
                if sender.send(WsMessage::Text(ping.to_string().into())).await.is_err() {
                    break;
                }
            }
            broadcast_res = rx.recv() => {
                match broadcast_res {
                    Ok(item) => {
                        if let Some(filter_sid) = subscribed_session {
                            if item.event.session_id != filter_sid {
                                continue;
                            }
                        }
                        let frame = serde_json::json!({
                            "type": "event",
                            "replay": false,
                            "seq_pk": item.seq_pk,
                            "event": item.event
                        });
                        if sender.send(WsMessage::Text(frame.to_string().into())).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                        let warn = serde_json::json!({
                            "type": "lagged",
                            "skipped": skipped,
                            "action": "replay_required"
                        });
                        if sender.send(WsMessage::Text(warn.to_string().into())).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(WsMessage::Text(txt))) => {
                        if let Ok(cmd) = serde_json::from_str::<serde_json::Value>(&txt) {
                            match cmd.get("type").and_then(|v| v.as_str()) {
                                Some("subscribe") => {
                                    subscribed_session = cmd
                                        .get("session_id")
                                        .and_then(|v| v.as_str())
                                        .and_then(|s| Uuid::parse_str(s).ok());
                                    if let Some(sid) = subscribed_session {
                                        let cursor = cmd.get("after_seq_pk").and_then(|v| v.as_i64());
                                        if let Ok(missed) = state.runtime.storage.list_events(sid, cursor, 500).await {
                                            for (seq_pk, event, _, _) in missed {
                                                let frame = serde_json::json!({
                                                    "type": "event",
                                                    "replay": true,
                                                    "seq_pk": seq_pk,
                                                    "event": event
                                                });
                                                let _ = sender.send(WsMessage::Text(frame.to_string().into())).await;
                                            }
                                        }
                                    }
                                }
                                Some("ingest") => {
                                    if let Some(ev_val) = cmd.get("event") {
                                        if let Ok(mut ev) = serde_json::from_value::<EventEnvelope>(ev_val.clone()) {
                                            if ev.content_hash.trim().is_empty() {
                                                ev.recompute_hash();
                                            }
                                            match state.runtime.ingest_event(ev).await {
                                                Ok(ack) => {
                                                    let msg = serde_json::json!({ "type": "ack", "ack": ack });
                                                    let _ = sender.send(WsMessage::Text(msg.to_string().into())).await;
                                                }
                                                Err(e) => {
                                                    let msg = serde_json::json!({ "type": "error", "error": e.to_string() });
                                                    let _ = sender.send(WsMessage::Text(msg.to_string().into())).await;
                                                }
                                            }
                                        }
                                    }
                                }
                                Some("ping") => {
                                    let _ = sender.send(WsMessage::Text(serde_json::json!({"type":"pong"}).to_string().into())).await;
                                }
                                _ => {}
                            }
                        }
                    }
                    Some(Ok(WsMessage::Close(_))) | None => break,
                    _ => {}
                }
            }
        }
    }
}

async fn openapi_spec() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "openapi": "3.1.0",
        "info": {
            "title": "SessionMesh Local Harness API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Universal AI Session Synchronization Harness REST & WebSocket API (USP v1.0.0)"
        },
        "servers": [{ "url": "/api/v1" }],
        "components": {
            "securitySchemes": {
                "bearerAuth": { "type": "http", "scheme": "bearer" }
            }
        },
        "security": [{ "bearerAuth": [] }],
        "paths": {
            "/health": { "get": { "summary": "Runtime health and storage integrity" } },
            "/sessions": {
                "get": { "summary": "List universal sessions" },
                "post": { "summary": "Create a universal session" }
            },
            "/sessions/{id}": {
                "get": { "summary": "Inspect session with branches, connections, mappings" },
                "patch": { "summary": "Update session metadata or privacy settings" },
                "delete": { "summary": "Delete session" }
            },
            "/sessions/{id}/messages": { "get": { "summary": "List ordered messages for session/branch" } },
            "/sessions/{id}/branches": {
                "get": { "summary": "List branches" },
                "post": { "summary": "Fork a new non-destructive branch" }
            },
            "/sessions/{id}/checkpoints": {
                "get": { "summary": "List checkpoints" },
                "post": { "summary": "Create a local SessionMesh checkpoint" }
            },
            "/sessions/{id}/connect": { "post": { "summary": "Connect provider and register native conversation mapping" } },
            "/sessions/{id}/disconnect": { "post": { "summary": "Disconnect provider from session" } },
            "/sessions/{id}/context/compile": { "post": { "summary": "Compile provider-compatible context package" } },
            "/sessions/{id}/context/handoff": { "post": { "summary": "Record user-authorized cross-provider handoff" } },
            "/sessions/{id}/workspace/send": { "post": { "summary": "Send prompt to selected API/local provider with compiled context" } },
            "/sessions/{id}/workspace/compare": { "post": { "summary": "Run parallel model comparison across selected providers" } },
            "/sessions/{id}/export": { "get": { "summary": "Export portable .sessionmesh archive (secrets stripped)" } },
            "/sessions/import": { "post": { "summary": "Import and validate portable .sessionmesh archive" } },
            "/events": { "post": { "summary": "Ingest a USP v1.0.0 event envelope idempotently" } },
            "/providers": { "get": { "summary": "List providers and explicit capability matrix" } },
            "/memory": {
                "get": { "summary": "List shared memory entries" },
                "post": { "summary": "Create shared memory entry" }
            },
            "/memory/search": { "get": { "summary": "SQLite FTS5 search over shared memory" } },
            "/artifacts": {
                "get": { "summary": "List content-addressable artifacts" },
                "post": { "summary": "Upload content-addressable artifact" }
            },
            "/sync/status": { "get": { "summary": "Inspect sync cursors, conflicts, and dead letters" } },
            "/ws": { "get": { "summary": "Authenticated WebSocket stream with cursor replay" } }
        }
    }))
}
