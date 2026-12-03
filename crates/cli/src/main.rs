use anyhow::{Context, Result};
use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{generate, Shell};
use sessionmesh_context::CompileOptions;
use sessionmesh_core::SessionMeshRuntime;
use sessionmesh_mcp::McpServer;
use sessionmesh_protocol::{ContextPolicy, PortableSessionArchive};
use sessionmesh_security::generate_scoped_token;
use std::path::{Path, PathBuf};
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

#[derive(Parser)]
#[command(
    name = "sessionmesh",
    version,
    about = "SessionMesh — One Session. Any AI. Everywhere. Local-first universal AI session synchronization harness."
)]
struct Cli {
    /// Data directory for SQLite WAL store, artifacts, and encrypted credential vault
    #[arg(long, env = "SESSIONMESH_DATA_DIR", global = true)]
    data_dir: Option<PathBuf>,

    /// Output machine-readable JSON
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize local SessionMesh data directory, database, and auth token
    Init,
    /// Start the SessionMesh local HTTP + WebSocket runtime
    Start {
        #[arg(long, env = "SESSIONMESH_HOST", default_value = "127.0.0.1")]
        host: String,
        #[arg(long, env = "SESSIONMESH_PORT", default_value_t = 4180)]
        port: u16,
        /// Optional path to built SvelteKit static dashboard directory
        #[arg(long)]
        dashboard_dir: Option<PathBuf>,
    },
    /// Stop a running local SessionMesh daemon recorded in the PID file
    Stop,
    /// Check local SessionMesh runtime and storage status
    Status {
        #[arg(long, env = "SESSIONMESH_HOST", default_value = "127.0.0.1")]
        host: String,
        #[arg(long, env = "SESSIONMESH_PORT", default_value_t = 4180)]
        port: u16,
    },
    /// Diagnose environment, database integrity, vault, providers, and local connectivity
    Doctor {
        #[arg(long, env = "SESSIONMESH_HOST", default_value = "127.0.0.1")]
        host: String,
        #[arg(long, env = "SESSIONMESH_PORT", default_value_t = 4180)]
        port: u16,
    },
    /// List registered AI providers and their declared capabilities
    Providers,
    /// Manage universal sessions
    Session {
        #[command(subcommand)]
        action: SessionCommands,
    },
    /// Inspect or compile provider-compatible session context
    Context {
        #[command(subcommand)]
        action: ContextCommands,
    },
    /// Synchronization status and event replay
    Sync {
        #[command(subcommand)]
        action: SyncCommands,
    },
    /// Content-addressable artifact operations
    Artifact {
        #[command(subcommand)]
        action: ArtifactCommands,
    },
    /// Provider-independent shared memory operations
    Memory {
        #[command(subcommand)]
        action: MemoryCommands,
    },
    /// Display recent structured security/audit logs
    Logs {
        #[arg(long, default_value_t = 50)]
        limit: i64,
    },
    /// Inspect or update runtime configuration
    Config {
        #[arg(long)]
        show_token: bool,
        #[arg(long)]
        set: Option<String>,
    },
    /// Model Context Protocol (MCP) server commands
    Mcp {
        #[command(subcommand)]
        action: McpCommands,
    },
    /// Optional self-hosted E2EE cross-device relay
    Relay {
        #[command(subcommand)]
        action: RelayCommands,
    },
    /// Generate shell completion scripts
    Completions { shell: Shell },
}

#[derive(Subcommand)]
enum SessionCommands {
    Create {
        title: String,
        #[arg(long, default_value = "")]
        description: String,
        #[arg(long, default_value = "")]
        instructions: String,
        #[arg(long)]
        tag: Vec<String>,
    },
    List {
        #[arg(long)]
        query: Option<String>,
    },
    Inspect {
        session_id: Uuid,
    },
    Connect {
        session_id: Uuid,
        provider_id: String,
        #[arg(long, default_value = "cli:local")]
        origin_id: String,
        #[arg(long)]
        native_conversation_id: Option<String>,
    },
    Disconnect {
        session_id: Uuid,
        provider_id: String,
    },
    Fork {
        session_id: Uuid,
        branch_name: String,
        #[arg(long)]
        from_message: Option<Uuid>,
    },
    Export {
        session_id: Uuid,
        #[arg(short, long)]
        output: PathBuf,
    },
    Import {
        input: PathBuf,
    },
    Delete {
        session_id: Uuid,
    },
}

#[derive(Subcommand)]
enum ContextCommands {
    Inspect {
        session_id: Uuid,
    },
    Compile {
        session_id: Uuid,
        #[arg(long, default_value = "generic")]
        target: String,
        #[arg(long, default_value = "full")]
        policy: String,
        #[arg(long, default_value_t = 8192)]
        budget: u64,
    },
}

#[derive(Subcommand)]
enum SyncCommands {
    Status,
    Replay {
        session_id: Uuid,
        #[arg(long, default_value_t = 0)]
        after_seq: i64,
    },
}

#[derive(Subcommand)]
enum ArtifactCommands {
    List {
        #[arg(long)]
        session_id: Option<Uuid>,
    },
    Add {
        path: PathBuf,
        #[arg(long)]
        session_id: Option<Uuid>,
        #[arg(long, default_value = "text/plain")]
        mime: String,
    },
}

#[derive(Subcommand)]
enum MemoryCommands {
    List {
        #[arg(long)]
        session_id: Option<Uuid>,
        #[arg(long)]
        search: Option<String>,
    },
    Add {
        title: String,
        content: String,
        #[arg(long)]
        session_id: Option<Uuid>,
        #[arg(long, default_value = "user")]
        scope: String,
        #[arg(long, default_value = "fact")]
        category: String,
    },
}

#[derive(Subcommand)]
enum McpCommands {
    /// Start MCP JSON-RPC 2.0 server over stdio
    Serve,
}

#[derive(Subcommand)]
enum RelayCommands {
    /// Start optional self-hosted E2EE relay server
    Serve {
        #[arg(long, env = "SESSIONMESH_RELAY_HOST", default_value = "127.0.0.1")]
        host: String,
        #[arg(long, env = "SESSIONMESH_RELAY_PORT", default_value_t = 4181)]
        port: u16,
        #[arg(long, env = "SESSIONMESH_RELAY_TOKEN")]
        token: Option<String>,
    },
}

fn default_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("sessionmesh")
}

fn pid_file(data_dir: &Path) -> PathBuf {
    data_dir.join("sessionmesh.pid")
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let is_mcp_stdio = matches!(
        cli.command,
        Commands::Mcp {
            action: McpCommands::Serve
        }
    );

    // Send logs to stderr so stdout remains clean for --json and MCP stdio transport
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        if is_mcp_stdio {
            EnvFilter::new("warn")
        } else {
            EnvFilter::new("info")
        }
    });
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();

    let data_dir = cli.data_dir.unwrap_or_else(default_data_dir);

    match cli.command {
        Commands::Completions { shell } => {
            let mut cmd = Cli::command();
            generate(shell, &mut cmd, "sessionmesh", &mut std::io::stdout());
        }
        Commands::Init => {
            let rt = SessionMeshRuntime::open(&data_dir).await?;
            let token = rt.auth_token()?;
            let out = serde_json::json!({
                "initialized": true,
                "data_dir": data_dir,
                "database": data_dir.join("sessionmesh.db"),
                "auth_token_preview": format!("{}...", &token[..12.min(token.len())]),
                "next_step": "Run `sessionmesh start` to launch the local API & WebSocket runtime."
            });
            print_output(cli.json, &out, || {
                println!("SessionMesh initialized.");
                println!("  Data directory : {}", data_dir.display());
                println!(
                    "  Database (WAL) : {}",
                    data_dir.join("sessionmesh.db").display()
                );
                println!(
                    "  Auth token     : {}... (run `sessionmesh config --show-token` to view)",
                    &token[..12.min(token.len())]
                );
                println!("  Next step      : sessionmesh start");
            });
        }
        Commands::Start {
            host,
            port,
            dashboard_dir,
        } => {
            let rt = SessionMeshRuntime::open(&data_dir).await?;
            let pid = std::process::id();
            std::fs::write(pid_file(&data_dir), pid.to_string())?;
            eprintln!("SessionMesh runtime starting on http://{host}:{port}/api/v1 (PID {pid})");
            eprintln!("Data directory: {}", data_dir.display());
            let res = sessionmesh_api::serve(rt, &host, port, dashboard_dir).await;
            let _ = std::fs::remove_file(pid_file(&data_dir));
            res?;
        }
        Commands::Stop => {
            let pfile = pid_file(&data_dir);
            if !pfile.exists() {
                print_output(
                    cli.json,
                    &serde_json::json!({"stopped": false, "reason": "no_pid_file"}),
                    || {
                        println!(
                            "No running SessionMesh PID file found at {}",
                            pfile.display()
                        )
                    },
                );
                return Ok(());
            }
            let pid_str = std::fs::read_to_string(&pfile)?.trim().to_string();
            #[cfg(windows)]
            {
                let _ = std::process::Command::new("taskkill")
                    .args(["/PID", &pid_str, "/F"])
                    .status();
            }
            #[cfg(not(windows))]
            {
                let _ = std::process::Command::new("kill")
                    .args(["-TERM", &pid_str])
                    .status();
            }
            let _ = std::fs::remove_file(&pfile);
            print_output(
                cli.json,
                &serde_json::json!({"stopped": true, "pid": pid_str}),
                || println!("Sent stop signal to SessionMesh PID {pid_str}"),
            );
        }
        Commands::Status { host, port } => {
            let rt = SessionMeshRuntime::open(&data_dir).await?;
            let health = rt.health().await?;
            let api_reachable = reqwest::Client::builder()
                .no_proxy()
                .build()
                .unwrap_or_default()
                .get(format!("http://{host}:{port}/api/v1/health"))
                .timeout(std::time::Duration::from_secs(2))
                .send()
                .await
                .map(|r| r.status().is_success())
                .unwrap_or(false);
            let out = serde_json::json!({
                "api_reachable": api_reachable,
                "endpoint": format!("http://{host}:{port}/api/v1"),
                "health": health
            });
            print_output(cli.json, &out, || {
                println!("SessionMesh Status");
                println!(
                    "  API Reachable  : {}",
                    if api_reachable {
                        "yes"
                    } else {
                        "no (start with `sessionmesh start`)"
                    }
                );
                println!("  DB Integrity   : {}", health.db_integrity_ok);
                println!("  Active Sessions: {}", health.active_sessions);
                println!("  Total Messages : {}", health.total_messages);
                println!("  Total Events   : {}", health.total_events);
                println!("  Sync Paused    : {}", health.sync_globally_paused);
            });
        }
        Commands::Doctor { host, port } => {
            let mut checks = Vec::new();
            let rt_res = SessionMeshRuntime::open(&data_dir).await;
            match rt_res {
                Ok(rt) => {
                    let integrity = rt.storage.integrity_check().await.unwrap_or(false);
                    checks.push(
                        serde_json::json!({"check": "sqlite_wal_integrity", "ok": integrity}),
                    );
                    let has_token = rt.auth_token().map(|t| !t.is_empty()).unwrap_or(false);
                    checks.push(
                        serde_json::json!({"check": "encrypted_vault_token", "ok": has_token}),
                    );
                    let providers = rt.list_providers().await.unwrap_or_default();
                    let configured_api = providers.iter().filter(|p| p.configured).count();
                    checks.push(serde_json::json!({
                        "check": "provider_registry",
                        "ok": !providers.is_empty(),
                        "total_providers": providers.len(),
                        "configured": configured_api
                    }));
                }
                Err(e) => {
                    checks.push(serde_json::json!({"check": "runtime_open", "ok": false, "error": e.to_string()}));
                }
            }
            let api_ok = reqwest::Client::builder()
                .no_proxy()
                .build()
                .unwrap_or_default()
                .get(format!("http://{host}:{port}/api/v1/health"))
                .timeout(std::time::Duration::from_secs(2))
                .send()
                .await
                .map(|r| r.status().is_success())
                .unwrap_or(false);
            checks.push(serde_json::json!({
                "check": "local_api_connectivity",
                "ok": api_ok,
                "endpoint": format!("http://{host}:{port}/api/v1")
            }));
            let out = serde_json::json!({ "data_dir": data_dir, "checks": checks });
            print_output(cli.json, &out, || {
                println!("SessionMesh Doctor Report");
                for c in &checks {
                    let mark = if c["ok"].as_bool() == Some(true) {
                        "[OK]"
                    } else {
                        "[WARN]"
                    };
                    println!("  {mark} {}", c["check"].as_str().unwrap_or(""));
                }
            });
        }
        Commands::Providers => {
            let rt = SessionMeshRuntime::open(&data_dir).await?;
            let providers = rt.list_providers().await?;
            print_output(
                cli.json,
                &serde_json::json!({"providers": providers}),
                || {
                    println!("{:<20} {:<14} {:<10} NOTES", "PROVIDER", "KIND", "READY");
                    for p in &providers {
                        println!(
                            "{:<20} {:<14} {:<10} {}",
                            p.provider_id,
                            p.kind.as_str(),
                            if p.configured { "yes" } else { "needs key" },
                            p.notes
                        );
                    }
                },
            );
        }
        Commands::Session { action } => {
            let rt = SessionMeshRuntime::open(&data_dir).await?;
            match action {
                SessionCommands::Create {
                    title,
                    description,
                    instructions,
                    tag,
                } => {
                    let (sess, branch) = rt
                        .storage
                        .create_session(&title, &description, &instructions, &tag, None)
                        .await?;
                    print_output(
                        cli.json,
                        &serde_json::json!({"session": sess, "branch": branch}),
                        || println!("Created session {} ({})", sess.session_id, sess.title),
                    );
                }
                SessionCommands::List { query } => {
                    let sessions = rt.storage.list_sessions(None, query.as_deref()).await?;
                    print_output(cli.json, &serde_json::json!({"sessions": sessions}), || {
                        for s in &sessions {
                            println!("{}  {:<10}  {}", s.session_id, s.status, s.title);
                        }
                    });
                }
                SessionCommands::Inspect { session_id } => {
                    let s = rt.storage.get_session(session_id).await?;
                    let branches = rt.storage.list_branches(session_id).await?;
                    let messages = rt.storage.list_messages(session_id, None, true).await?;
                    let mappings = rt.storage.list_mappings(session_id).await?;
                    let out = serde_json::json!({
                        "session": s,
                        "branches": branches,
                        "message_count": messages.len(),
                        "mappings": mappings
                    });
                    print_output(cli.json, &out, || {
                        println!("Session : {} ({})", s.title, s.session_id);
                        println!(
                            "Status  : {} | Clock: {} | Branches: {} | Messages: {}",
                            s.status,
                            s.logical_clock,
                            branches.len(),
                            messages.len()
                        );
                    });
                }
                SessionCommands::Connect {
                    session_id,
                    provider_id,
                    origin_id,
                    native_conversation_id,
                } => {
                    let s = rt.storage.get_session(session_id).await?;
                    let (conn, mapping) = rt
                        .storage
                        .connect_provider(
                            session_id,
                            s.active_branch_id,
                            &provider_id,
                            &origin_id,
                            native_conversation_id.as_deref(),
                            None,
                        )
                        .await?;
                    print_output(
                        cli.json,
                        &serde_json::json!({"connection": conn, "mapping": mapping}),
                        || println!("Connected provider `{provider_id}` to session {session_id}"),
                    );
                }
                SessionCommands::Disconnect {
                    session_id,
                    provider_id,
                } => {
                    rt.storage
                        .disconnect_provider(session_id, &provider_id, None)
                        .await?;
                    print_output(
                        cli.json,
                        &serde_json::json!({"disconnected": true, "session_id": session_id, "provider_id": provider_id}),
                        || {
                            println!(
                                "Disconnected provider `{provider_id}` from session {session_id}"
                            )
                        },
                    );
                }
                SessionCommands::Fork {
                    session_id,
                    branch_name,
                    from_message,
                } => {
                    let s = rt.storage.get_session(session_id).await?;
                    let b = rt
                        .storage
                        .create_branch(session_id, &branch_name, s.active_branch_id, from_message)
                        .await?;
                    print_output(cli.json, &serde_json::json!({"branch": b}), || {
                        println!("Forked branch `{}` ({})", b.name, b.branch_id)
                    });
                }
                SessionCommands::Export { session_id, output } => {
                    let archive = rt.export_session_archive(session_id).await?;
                    let json = serde_json::to_string_pretty(&archive)?;
                    std::fs::write(&output, json)?;
                    print_output(
                        cli.json,
                        &serde_json::json!({"exported": true, "path": output, "manifest": archive.manifest}),
                        || {
                            println!(
                                "Exported session {session_id} -> {} (sha256: {})",
                                output.display(),
                                archive.manifest.integrity_sha256
                            )
                        },
                    );
                }
                SessionCommands::Import { input } => {
                    let raw = std::fs::read_to_string(&input)
                        .with_context(|| format!("failed reading {}", input.display()))?;
                    let archive: PortableSessionArchive = serde_json::from_str(&raw)?;
                    let (sess, branch) = rt.import_session_archive(archive).await?;
                    print_output(
                        cli.json,
                        &serde_json::json!({"imported": true, "session": sess, "branch": branch}),
                        || println!("Imported session `{}` as {}", sess.title, sess.session_id),
                    );
                }
                SessionCommands::Delete { session_id } => {
                    rt.storage.delete_session(session_id).await?;
                    print_output(
                        cli.json,
                        &serde_json::json!({"deleted": true, "session_id": session_id}),
                        || println!("Deleted session {session_id}"),
                    );
                }
            }
        }
        Commands::Context { action } => {
            let rt = SessionMeshRuntime::open(&data_dir).await?;
            match action {
                ContextCommands::Inspect { session_id } => {
                    let compiled = rt
                        .compile_context(session_id, None, CompileOptions::default())
                        .await?;
                    print_output(cli.json, &serde_json::to_value(&compiled)?, || {
                        println!(
                            "Context Snapshot {} | Included: {} | Excluded: {} | Est. Tokens: {}/{}",
                            compiled.snapshot_id,
                            compiled.included_messages.len(),
                            compiled.excluded_message_ids.len(),
                            compiled.estimated_tokens,
                            compiled.token_budget
                        );
                    });
                }
                ContextCommands::Compile {
                    session_id,
                    target,
                    policy,
                    budget,
                } => {
                    let pol = match policy.as_str() {
                        "incremental" => ContextPolicy::Incremental,
                        "recent_messages" => ContextPolicy::RecentMessages,
                        "relevant" => ContextPolicy::Relevant,
                        "summarized" => ContextPolicy::Summarized,
                        _ => ContextPolicy::Full,
                    };
                    let compiled = rt
                        .compile_context(
                            session_id,
                            None,
                            CompileOptions {
                                target_provider: target,
                                policy: pol,
                                token_budget: budget,
                                ..Default::default()
                            },
                        )
                        .await?;
                    print_output(cli.json, &serde_json::to_value(&compiled)?, || {
                        println!("{}", compiled.formatted_prompt);
                    });
                }
            }
        }
        Commands::Sync { action } => {
            let rt = SessionMeshRuntime::open(&data_dir).await?;
            match action {
                SyncCommands::Status => {
                    let cursors = rt.storage.list_sync_cursors(None).await?;
                    let conflicts = rt.storage.list_conflicts(None).await?;
                    let out = serde_json::json!({"cursors": cursors, "conflicts": conflicts});
                    print_output(cli.json, &out, || {
                        println!(
                            "Sync Cursors: {} | Open Conflicts: {}",
                            cursors.len(),
                            conflicts.len()
                        );
                    });
                }
                SyncCommands::Replay {
                    session_id,
                    after_seq,
                } => {
                    let events = rt
                        .storage
                        .list_events(session_id, Some(after_seq), 500)
                        .await?;
                    let out: Vec<_> = events
                        .iter()
                        .map(|(seq, ev, status, lat)| {
                            serde_json::json!({"seq_pk": seq, "status": status, "latency_ms": lat, "event": ev})
                        })
                        .collect();
                    print_output(cli.json, &serde_json::json!({"events": out}), || {
                        for (seq, ev, status, _) in &events {
                            println!(
                                "#{seq} [clock={}] {} ({}) via {}",
                                ev.logical_clock,
                                ev.event_type.as_str(),
                                status,
                                ev.provider_id
                            );
                        }
                    });
                }
            }
        }
        Commands::Artifact { action } => {
            let rt = SessionMeshRuntime::open(&data_dir).await?;
            match action {
                ArtifactCommands::List { session_id } => {
                    let arts = rt.storage.list_artifacts(session_id).await?;
                    print_output(cli.json, &serde_json::json!({"artifacts": arts}), || {
                        for a in &arts {
                            println!(
                                "{}  {} ({} bytes, sha256:{}...)",
                                a.artifact_id,
                                a.filename,
                                a.size_bytes,
                                &a.content_hash[..12]
                            );
                        }
                    });
                }
                ArtifactCommands::Add {
                    path,
                    session_id,
                    mime,
                } => {
                    let bytes = std::fs::read(&path)?;
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("artifact.bin");
                    let rec = rt
                        .store_artifact(session_id, name, &mime, "cli", &bytes)
                        .await?;
                    print_output(cli.json, &serde_json::json!({"artifact": rec}), || {
                        println!(
                            "Stored artifact {} ({}, sha256:{})",
                            rec.artifact_id, rec.filename, rec.content_hash
                        );
                    });
                }
            }
        }
        Commands::Memory { action } => {
            let rt = SessionMeshRuntime::open(&data_dir).await?;
            match action {
                MemoryCommands::List { session_id, search } => {
                    let entries = if let Some(q) = search {
                        rt.storage.search_memory_fts(&q).await?
                    } else {
                        rt.storage.list_memory(session_id, None).await?
                    };
                    print_output(cli.json, &serde_json::json!({"memory": entries}), || {
                        for m in &entries {
                            println!(
                                "{}  [{}/{}] {}: {}",
                                m.memory_id, m.scope, m.category, m.title, m.content
                            );
                        }
                    });
                }
                MemoryCommands::Add {
                    title,
                    content,
                    session_id,
                    scope,
                    category,
                } => {
                    let entry = rt
                        .storage
                        .create_memory(
                            session_id, None, &scope, &category, &title, &content, "cli", "shared",
                            None,
                        )
                        .await?;
                    print_output(cli.json, &serde_json::json!({"memory": entry}), || {
                        println!("Added memory {} ({})", entry.memory_id, entry.title);
                    });
                }
            }
        }
        Commands::Logs { limit } => {
            let rt = SessionMeshRuntime::open(&data_dir).await?;
            let logs = rt.storage.list_audit_logs(limit).await?;
            print_output(cli.json, &serde_json::json!({"audit_logs": logs}), || {
                for l in &logs {
                    println!(
                        "{} [{}] {} {} -> {}",
                        l.created_at.to_rfc3339(),
                        l.outcome,
                        l.actor,
                        l.action,
                        l.resource_type
                    );
                }
            });
        }
        Commands::Config { show_token, set } => {
            let rt = SessionMeshRuntime::open(&data_dir).await?;
            if let Some(kv) = set {
                if let Some((k, v)) = kv.split_once('=') {
                    rt.storage
                        .set_setting(k.trim(), &serde_json::Value::String(v.trim().to_string()))
                        .await?;
                }
            }
            let settings = rt.storage.get_all_settings().await?;
            let token = if show_token {
                Some(rt.auth_token()?)
            } else {
                None
            };
            let out = serde_json::json!({
                "data_dir": data_dir,
                "settings": settings,
                "auth_token": token
            });
            print_output(cli.json, &out, || {
                println!("Data directory: {}", data_dir.display());
                if let Some(ref t) = token {
                    println!("Auth token    : {t}");
                }
                for (k, v) in &settings {
                    println!("  {k} = {v}");
                }
            });
        }
        Commands::Mcp { action } => match action {
            McpCommands::Serve => {
                let rt = SessionMeshRuntime::open(&data_dir).await?;
                let server = McpServer::new(rt);
                server.serve_stdio().await?;
            }
        },
        Commands::Relay { action } => match action {
            RelayCommands::Serve { host, port, token } => {
                let tok = token.unwrap_or_else(|| generate_scoped_token("sm_relay"));
                eprintln!("Relay token: {tok}");
                sessionmesh_relay::serve_relay(&host, port, tok).await?;
            }
        },
    }

    Ok(())
}

fn print_output<F: FnOnce()>(json_mode: bool, value: &serde_json::Value, human: F) {
    if json_mode {
        println!("{}", serde_json::to_string_pretty(value).unwrap());
    } else {
        human();
    }
}
