use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sessionmesh_security::{constant_time_eq, EncryptedEnvelope};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use uuid::Uuid;

/// Opaque E2EE envelope stored by the zero-knowledge relay.
/// The relay server NEVER receives decryption keys and cannot inspect session plaintext.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelayCipherRecord {
    pub seq: u64,
    pub packet_id: Uuid,
    pub room_id: String,
    pub sender_device_id: String,
    pub envelope: EncryptedEnvelope,
    pub received_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct RelayState {
    pub auth_token: String,
    pub rooms: Arc<RwLock<HashMap<String, Vec<RelayCipherRecord>>>>,
}

impl RelayState {
    pub fn new(auth_token: String) -> Self {
        Self {
            auth_token,
            rooms: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

pub fn build_relay_router(state: RelayState) -> Router {
    Router::new()
        .route("/health", get(relay_health))
        .route(
            "/relay/v1/rooms/{room_id}/packets",
            post(push_packet).get(pull_packets),
        )
        .with_state(state)
}

pub async fn serve_relay(host: &str, port: u16, auth_token: String) -> std::io::Result<()> {
    let router = build_relay_router(RelayState::new(auth_token));
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("SessionMesh E2EE Relay listening on http://{addr}");
    axum::serve(listener, router).await
}

fn check_auth(headers: &HeaderMap, expected: &str) -> Result<(), StatusCode> {
    let tok = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "));
    match tok {
        Some(t) if constant_time_eq(t, expected) => Ok(()),
        _ => Err(StatusCode::UNAUTHORIZED),
    }
}

async fn relay_health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "healthy",
        "mode": "zero-knowledge-e2ee-relay",
        "cipher": "XChaCha20-Poly1305"
    }))
}

#[derive(Deserialize)]
struct PushPacketReq {
    sender_device_id: String,
    envelope: EncryptedEnvelope,
}

async fn push_packet(
    State(state): State<RelayState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
    Json(req): Json<PushPacketReq>,
) -> Result<(StatusCode, Json<RelayCipherRecord>), StatusCode> {
    check_auth(&headers, &state.auth_token)?;
    if req.envelope.alg != "XChaCha20-Poly1305" {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut rooms = state.rooms.write().unwrap();
    let list = rooms.entry(room_id.clone()).or_default();
    let seq = (list.len() as u64) + 1;
    let rec = RelayCipherRecord {
        seq,
        packet_id: Uuid::now_v7(),
        room_id,
        sender_device_id: req.sender_device_id,
        envelope: req.envelope,
        received_at: Utc::now(),
    };
    list.push(rec.clone());
    Ok((StatusCode::CREATED, Json(rec)))
}

#[derive(Deserialize)]
struct PullQuery {
    #[serde(default)]
    after_seq: u64,
}

async fn pull_packets(
    State(state): State<RelayState>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
    Query(q): Query<PullQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    check_auth(&headers, &state.auth_token)?;
    let rooms = state.rooms.read().unwrap();
    let packets: Vec<RelayCipherRecord> = rooms
        .get(&room_id)
        .map(|list| {
            list.iter()
                .filter(|r| r.seq > q.after_seq)
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    Ok(Json(serde_json::json!({ "packets": packets })))
}

#[cfg(test)]
mod tests {
    use sessionmesh_security::{decrypt_xchacha20, encrypt_xchacha20, generate_key_256};

    #[test]
    fn relay_never_sees_plaintext() {
        let key = generate_key_256();
        let secret_msg = b"confidential user session event";
        let env = encrypt_xchacha20(&key, secret_msg).unwrap();
        let serialized = serde_json::to_string(&env).unwrap();
        assert!(!serialized.contains("confidential"));
        assert_eq!(decrypt_xchacha20(&key, &env).unwrap(), secret_msg);
    }
}
