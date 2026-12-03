use sessionmesh_context::CompileOptions;
use sessionmesh_core::SessionMeshRuntime;
use sessionmesh_protocol::{ContextPolicy, EventEnvelope, EventType};
use std::time::Instant;
use uuid::Uuid;

#[tokio::main]
async fn main() {
    let tmp = tempfile::tempdir().expect("tempdir");

    // 1. Cold startup
    let t0 = Instant::now();
    let rt = SessionMeshRuntime::open(tmp.path())
        .await
        .expect("open runtime");
    let cold_startup_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let (sess, branch) = rt
        .storage
        .create_session("Benchmark Session", "", "Bench instructions", &[], None)
        .await
        .expect("create session");

    // 2. Event ingestion + live broadcast propagation latency (500 messages)
    let mut rx = rt.subscribe();
    let event_count = 500usize;
    let mut latencies_ms = Vec::with_capacity(event_count);
    let ingest_start = Instant::now();
    for i in 0..event_count {
        let ev = EventEnvelope::new(
            sess.session_id,
            branch.branch_id,
            "bench:origin",
            "claude-web",
            EventType::MessageCreated,
            (i as u64) + 2,
            (i as u64) + 1,
            format!("bench:msg:{i}"),
            serde_json::json!({
                "message_id": Uuid::now_v7(),
                "role": if i % 2 == 0 { "user" } else { "assistant" },
                "blocks": [{"type": "text", "text": format!("Benchmark message payload #{i} describing distributed event sourcing and local-first AI sessions.")}]
            }),
        );
        let t = Instant::now();
        rt.ingest_event(ev).await.expect("ingest");
        let _ = rx.recv().await.expect("broadcast");
        latencies_ms.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let total_ingest_secs = ingest_start.elapsed().as_secs_f64();
    latencies_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p50_ms = latencies_ms[event_count / 2];
    let p95_ms = latencies_ms[(event_count as f64 * 0.95) as usize];
    let p99_ms = latencies_ms[(event_count as f64 * 0.99) as usize];
    let events_per_sec = event_count as f64 / total_ingest_secs;

    // 3. Context compilation latency on 500-message session
    let tc = Instant::now();
    let compiled = rt
        .compile_context(
            sess.session_id,
            Some(branch.branch_id),
            CompileOptions {
                target_provider: "gemini-api".into(),
                policy: ContextPolicy::Full,
                token_budget: 16384,
                ..Default::default()
            },
        )
        .await
        .expect("compile");
    let compile_ms = tc.elapsed().as_secs_f64() * 1000.0;

    // 4. SQLite query latency (list 500 messages)
    let tq = Instant::now();
    let msgs = rt
        .storage
        .list_messages(sess.session_id, Some(branch.branch_id), true)
        .await
        .expect("list messages");
    let query_ms = tq.elapsed().as_secs_f64() * 1000.0;

    // 5. Artifact deduplication
    let payload = vec![b'X'; 64 * 1024];
    let ta1 = Instant::now();
    let a1 = rt
        .store_artifact(
            Some(sess.session_id),
            "doc1.txt",
            "text/plain",
            "bench",
            &payload,
        )
        .await
        .expect("artifact1");
    let artifact_write_ms = ta1.elapsed().as_secs_f64() * 1000.0;
    let ta2 = Instant::now();
    let a2 = rt
        .store_artifact(
            Some(sess.session_id),
            "doc2.txt",
            "text/plain",
            "bench",
            &payload,
        )
        .await
        .expect("artifact2");
    let artifact_dedup_ms = ta2.elapsed().as_secs_f64() * 1000.0;

    // 6. Export + Import 500-message session archive
    let te = Instant::now();
    let archive = rt
        .export_session_archive(sess.session_id)
        .await
        .expect("export");
    let export_ms = te.elapsed().as_secs_f64() * 1000.0;

    let tmp2 = tempfile::tempdir().expect("tempdir2");
    let rt2 = SessionMeshRuntime::open(tmp2.path())
        .await
        .expect("open rt2");
    let ti = Instant::now();
    let _ = rt2.import_session_archive(archive).await.expect("import");
    let import_ms = ti.elapsed().as_secs_f64() * 1000.0;

    let report = serde_json::json!({
        "workload": {
            "event_count": event_count,
            "message_count": msgs.len(),
            "artifact_size_bytes": payload.len()
        },
        "results": {
            "cold_startup_ms": (cold_startup_ms * 100.0).round() / 100.0,
            "event_throughput_per_sec": (events_per_sec * 10.0).round() / 10.0,
            "propagation_p50_ms": (p50_ms * 100.0).round() / 100.0,
            "propagation_p95_ms": (p95_ms * 100.0).round() / 100.0,
            "propagation_p99_ms": (p99_ms * 100.0).round() / 100.0,
            "context_compile_500_msgs_ms": (compile_ms * 100.0).round() / 100.0,
            "compiled_included_messages": compiled.included_messages.len(),
            "sqlite_list_500_msgs_ms": (query_ms * 100.0).round() / 100.0,
            "artifact_write_64kb_ms": (artifact_write_ms * 100.0).round() / 100.0,
            "artifact_dedup_64kb_ms": (artifact_dedup_ms * 100.0).round() / 100.0,
            "artifact_hashes_equal": a1.content_hash == a2.content_hash,
            "export_500_msgs_ms": (export_ms * 100.0).round() / 100.0,
            "import_500_msgs_ms": (import_ms * 100.0).round() / 100.0,
            "p95_under_200ms_target": p95_ms < 200.0
        }
    });
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
}
