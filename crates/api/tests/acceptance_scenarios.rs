use axum::http::StatusCode;
use sessionmesh_api::build_router;
use sessionmesh_core::SessionMeshRuntime;
use sessionmesh_protocol::{EventEnvelope, EventType};
use sessionmesh_security::OriginValidator;
use std::net::SocketAddr;
use tokio::net::TcpListener;
use uuid::Uuid;

async fn spawn_test_server(
    data_dir: &std::path::Path,
) -> (String, String, tokio::task::JoinHandle<()>) {
    let rt = SessionMeshRuntime::open(data_dir).await.unwrap();
    let token = rt.auth_token().unwrap();
    let app = build_router(rt, OriginValidator::default_local(4180), None);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (format!("http://{addr}"), token, handle)
}

#[tokio::test]
async fn scenario_b_universal_api_workspace_switch_providers() {
    let tmp = tempfile::tempdir().unwrap();
    let (base, token, handle) = spawn_test_server(tmp.path()).await;
    let client = reqwest::Client::builder().no_proxy().build().unwrap();

    // Create universal session
    let created: serde_json::Value = client
        .post(format!("{base}/api/v1/sessions"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "title": "Scenario B Multi-Provider",
            "shared_instructions": "Prefer deterministic designs."
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let sid = created["session"]["session_id"].as_str().unwrap();

    // Send prompt to fixture-alpha
    let turn1: serde_json::Value = client
        .post(format!("{base}/api/v1/sessions/{sid}/workspace/send"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "provider_id": "fixture-alpha",
            "prompt": "Outline a WAL event store"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(turn1["assistant_message"]["provider_id"], "fixture-alpha");

    // Switch provider to fixture-beta in the same universal session
    let turn2: serde_json::Value = client
        .post(format!("{base}/api/v1/sessions/{sid}/workspace/send"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "provider_id": "fixture-beta",
            "prompt": "Review crash recovery guarantees"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(turn2["assistant_message"]["provider_id"], "fixture-beta");
    assert!(turn2["assistant_message"]["plain_text"]
        .as_str()
        .unwrap()
        .contains("2 compiled context messages"));

    // Verify both responses belong to the same universal session
    let msgs: serde_json::Value = client
        .get(format!("{base}/api/v1/sessions/{sid}/messages"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(msgs["messages"].as_array().unwrap().len(), 4);
    handle.abort();
}

#[tokio::test]
async fn scenario_c_crash_recovery_replay_and_deduplication() {
    let tmp = tempfile::tempdir().unwrap();
    let sid: Uuid;
    let bid: Uuid;
    let ev1: EventEnvelope;

    // Boot #1: create session, ingest events, then drop runtime (simulate restart)
    {
        let rt = SessionMeshRuntime::open(tmp.path()).await.unwrap();
        let (sess, branch) = rt
            .storage
            .create_session("Scenario C Recovery", "", "", &[], None)
            .await
            .unwrap();
        sid = sess.session_id;
        bid = branch.branch_id;

        ev1 = EventEnvelope::new(
            sid,
            bid,
            "ext:claude-1",
            "claude-web",
            EventType::MessageCreated,
            2,
            1,
            "recovery-idem-1",
            serde_json::json!({
                "message_id": Uuid::now_v7(),
                "role": "user",
                "blocks": [{"type": "text", "text": "Persisted before restart"}]
            }),
        );
        let ack = rt.ingest_event(ev1.clone()).await.unwrap();
        assert!(!ack.duplicate);
    }

    // Boot #2: reopen from SQLite WAL, replay ev1 (duplicate) + ingest new offline event
    {
        let rt = SessionMeshRuntime::open(tmp.path()).await.unwrap();
        let dup = rt.ingest_event(ev1.clone()).await.unwrap();
        assert!(
            dup.duplicate,
            "replayed acknowledged event must deduplicate"
        );

        let ev2 = EventEnvelope::new(
            sid,
            bid,
            "ext:gemini-1",
            "gemini-web",
            EventType::MessageCompleted,
            3,
            2,
            "recovery-idem-2",
            serde_json::json!({
                "message_id": Uuid::now_v7(),
                "role": "assistant",
                "blocks": [{"type": "text", "text": "Captured after reconnect"}]
            }),
        );
        let ack2 = rt.ingest_event(ev2).await.unwrap();
        assert!(!ack2.duplicate);

        let msgs = rt
            .storage
            .list_messages(sid, Some(bid), true)
            .await
            .unwrap();
        assert_eq!(
            msgs.len(),
            2,
            "no lost or duplicated messages after restart"
        );
        let events = rt.storage.list_events(sid, Some(0), 100).await.unwrap();
        assert!(events.len() >= 3);
    }
}

#[tokio::test]
async fn scenario_d_privacy_security_origin_auth_and_disconnect() {
    let tmp = tempfile::tempdir().unwrap();
    let (base, token, handle) = spawn_test_server(tmp.path()).await;
    let client = reqwest::Client::builder().no_proxy().build().unwrap();

    // 1. Unauthorized request rejected
    let unauth = client
        .get(format!("{base}/api/v1/sessions"))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 2. Spoofed evil origin rejected
    let spoofed = client
        .get(format!("{base}/api/v1/sessions"))
        .bearer_auth(&token)
        .header("Origin", "https://evil-site.example")
        .send()
        .await
        .unwrap();
    assert_eq!(spoofed.status(), StatusCode::FORBIDDEN);

    // 3. Create session, connect claude-web, ingest public + private message
    let created: serde_json::Value = client
        .post(format!("{base}/api/v1/sessions"))
        .bearer_auth(&token)
        .json(&serde_json::json!({ "title": "Scenario D Privacy" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let sid = created["session"]["session_id"].as_str().unwrap();
    let bid = created["branch"]["branch_id"].as_str().unwrap();

    client
        .post(format!("{base}/api/v1/sessions/{sid}/connect"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "provider_id": "claude-web",
            "origin_id": "ext:claude-d",
            "native_conversation_id": "claude-conv-d"
        }))
        .send()
        .await
        .unwrap();

    let private_msg_id = Uuid::now_v7();
    let ev_priv = EventEnvelope::new(
        Uuid::parse_str(sid).unwrap(),
        Uuid::parse_str(bid).unwrap(),
        "ext:claude-d",
        "claude-web",
        EventType::MessageCreated,
        2,
        1,
        "priv-msg-1",
        serde_json::json!({
            "message_id": private_msg_id,
            "role": "user",
            "blocks": [{"type": "text", "text": "PRIVATE_DO_NOT_SHARE sk-proj-secret12345678901234567890"}],
            "excluded_from_sync": true
        }),
    );
    let r = client
        .post(format!("{base}/api/v1/events"))
        .bearer_auth(&token)
        .json(&ev_priv)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);

    // 4. Compile context for gemini-web -> excluded message MUST NOT appear
    let compiled: serde_json::Value = client
        .post(format!("{base}/api/v1/sessions/{sid}/context/compile"))
        .bearer_auth(&token)
        .json(&serde_json::json!({
            "target_provider": "gemini-web",
            "policy": "full"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(!compiled["formatted_prompt"]
        .as_str()
        .unwrap()
        .contains("PRIVATE_DO_NOT_SHARE"));
    assert_eq!(
        compiled["excluded_message_ids"].as_array().unwrap().len(),
        1
    );

    // 5. Disconnect claude-web -> further ingestion MUST BE DENIED (403)
    client
        .post(format!("{base}/api/v1/sessions/{sid}/disconnect"))
        .bearer_auth(&token)
        .json(&serde_json::json!({ "provider_id": "claude-web" }))
        .send()
        .await
        .unwrap();

    let ev_after = EventEnvelope::new(
        Uuid::parse_str(sid).unwrap(),
        Uuid::parse_str(bid).unwrap(),
        "ext:claude-d",
        "claude-web",
        EventType::MessageCreated,
        3,
        2,
        "after-disconnect",
        serde_json::json!({
            "message_id": Uuid::now_v7(),
            "role": "user",
            "blocks": [{"type": "text", "text": "Should be denied"}]
        }),
    );
    let denied = client
        .post(format!("{base}/api/v1/events"))
        .bearer_auth(&token)
        .json(&ev_after)
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);

    // 6. Inspect audit logs for accidental credential exposure
    let audits: serde_json::Value = client
        .get(format!("{base}/api/v1/audit-logs"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let audit_str = serde_json::to_string(&audits).unwrap();
    assert!(!audit_str.contains(&token));
    assert!(!audit_str.contains("sk-proj-secret"));

    // 7. SQL injection attempt in search query is safely parameterized
    let sqli = client
        .get(format!("{base}/api/v1/sessions?q=%27%20OR%201%3D1%20--"))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(sqli.status(), StatusCode::OK);
    let sqli_body: serde_json::Value = sqli.json().await.unwrap();
    assert_eq!(sqli_body["sessions"].as_array().unwrap().len(), 0);

    handle.abort();
}

#[tokio::test]
async fn scenario_e_archive_tampering_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let rt = SessionMeshRuntime::open(tmp.path()).await.unwrap();
    let (sess, _) = rt
        .storage
        .create_session(
            "Tamper Test",
            "",
            "Secret sk-ant-1234567890abcdef1234",
            &[],
            None,
        )
        .await
        .unwrap();
    let mut archive = rt.export_session_archive(sess.session_id).await.unwrap();
    // Secrets stripped on export
    assert!(!archive.session.shared_instructions.contains("sk-ant-"));
    assert!(archive.manifest.secrets_stripped);

    // Tamper with archive title -> integrity SHA-256 verification MUST reject import
    archive.session.title = "Tampered Title".into();
    assert!(rt.import_session_archive(archive).await.is_err());
}
