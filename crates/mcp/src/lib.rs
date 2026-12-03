use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sessionmesh_context::CompileOptions;
use sessionmesh_core::SessionMeshRuntime;
use sessionmesh_protocol::{ContextPolicy, USP_PROTOCOL_VERSION};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use uuid::Uuid;

pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
}

pub struct McpServer {
    runtime: Arc<SessionMeshRuntime>,
}

impl McpServer {
    pub fn new(runtime: Arc<SessionMeshRuntime>) -> Self {
        Self { runtime }
    }

    pub async fn serve_stdio(&self) -> std::io::Result<()> {
        let stdin = BufReader::new(tokio::io::stdin());
        let mut stdout = tokio::io::stdout();
        let mut lines = stdin.lines();

        while let Some(line) = lines.next_line().await? {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
                Ok(r) => r,
                Err(e) => {
                    let resp = JsonRpcResponse {
                        jsonrpc: "2.0".into(),
                        id: Value::Null,
                        result: None,
                        error: Some(JsonRpcError {
                            code: -32700,
                            message: format!("Parse error: {e}"),
                        }),
                    };
                    let out = serde_json::to_string(&resp).unwrap();
                    stdout.write_all(out.as_bytes()).await?;
                    stdout.write_all(b"\n").await?;
                    stdout.flush().await?;
                    continue;
                }
            };
            if let Some(resp) = self.handle_request(req).await {
                let out = serde_json::to_string(&resp).unwrap();
                stdout.write_all(out.as_bytes()).await?;
                stdout.write_all(b"\n").await?;
                stdout.flush().await?;
            }
        }
        Ok(())
    }

    pub async fn handle_request(&self, req: JsonRpcRequest) -> Option<JsonRpcResponse> {
        let id = req.id?; // Notifications have no id and expect no reply

        let res = match req.method.as_str() {
            "initialize" => Ok(json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "listChanged": false }
                },
                "serverInfo": {
                    "name": "sessionmesh-mcp",
                    "version": env!("CARGO_PKG_VERSION"),
                    "usp_version": USP_PROTOCOL_VERSION
                }
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tool_definitions() })),
            "resources/list" => {
                let sessions = self
                    .runtime
                    .storage
                    .list_sessions(Some("active"), None)
                    .await
                    .unwrap_or_default();
                let resources: Vec<Value> = sessions
                    .into_iter()
                    .map(|s| {
                        json!({
                            "uri": format!("sessionmesh://sessions/{}", s.session_id),
                            "name": s.title,
                            "mimeType": "application/json",
                            "description": format!("Universal session {} (USP v{})", s.session_id, USP_PROTOCOL_VERSION)
                        })
                    })
                    .collect();
                Ok(json!({ "resources": resources }))
            }
            "resources/read" => self.handle_resource_read(&req.params).await,
            "tools/call" => self.handle_tool_call(&req.params).await,
            _ => Err((-32601, format!("Method not found: {}", req.method))),
        };

        Some(match res {
            Ok(result) => JsonRpcResponse {
                jsonrpc: "2.0".into(),
                id,
                result: Some(result),
                error: None,
            },
            Err((code, message)) => JsonRpcResponse {
                jsonrpc: "2.0".into(),
                id,
                result: None,
                error: Some(JsonRpcError { code, message }),
            },
        })
    }

    async fn handle_resource_read(&self, params: &Value) -> Result<Value, (i32, String)> {
        let uri = params
            .get("uri")
            .and_then(|v| v.as_str())
            .ok_or((-32602, "missing uri".to_string()))?;
        let sid_str = uri.strip_prefix("sessionmesh://sessions/").ok_or((
            -32602,
            "unsupported resource URI (only sessionmesh://sessions/<id> permitted)".to_string(),
        ))?;
        let sid =
            Uuid::parse_str(sid_str).map_err(|_| (-32602, "invalid session UUID".to_string()))?;
        let compiled = self
            .runtime
            .compile_context(sid, None, CompileOptions::default())
            .await
            .map_err(|e| (-32000, e.to_string()))?;
        Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "application/json",
                "text": serde_json::to_string_pretty(&compiled).unwrap()
            }]
        }))
    }

    async fn handle_tool_call(&self, params: &Value) -> Result<Value, (i32, String)> {
        let name = params
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or((-32602, "missing tool name".to_string()))?;
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

        let _ = self
            .runtime
            .storage
            .write_audit_log(
                "mcp",
                &format!("mcp.tool.{name}"),
                "mcp",
                args.get("session_id").and_then(|v| v.as_str()),
                "allowed",
                args.clone(),
            )
            .await;

        let out: Value = match name {
            "list_sessions" => {
                let q = args.get("query").and_then(|v| v.as_str());
                let sessions = self
                    .runtime
                    .storage
                    .list_sessions(Some("active"), q)
                    .await
                    .map_err(|e| (-32000, e.to_string()))?;
                json!({ "sessions": sessions })
            }
            "get_session_context" => {
                let sid = parse_uuid_arg(&args, "session_id")?;
                let session = self
                    .runtime
                    .storage
                    .get_session(sid)
                    .await
                    .map_err(|e| (-32000, e.to_string()))?;
                let messages = self
                    .runtime
                    .storage
                    .list_messages(sid, Some(session.active_branch_id), false)
                    .await
                    .map_err(|e| (-32000, e.to_string()))?;
                json!({ "session": session, "messages": messages })
            }
            "search_messages" => {
                let query = args
                    .get("query")
                    .and_then(|v| v.as_str())
                    .ok_or((-32602, "missing query".to_string()))?;
                let sid = args
                    .get("session_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                let msgs = self
                    .runtime
                    .storage
                    .search_messages(query, sid, 50)
                    .await
                    .map_err(|e| (-32000, e.to_string()))?;
                json!({ "messages": msgs })
            }
            "compile_context" => {
                let sid = parse_uuid_arg(&args, "session_id")?;
                let target_provider = args
                    .get("target_provider")
                    .and_then(|v| v.as_str())
                    .unwrap_or("mcp-client")
                    .to_string();
                let policy = match args.get("policy").and_then(|v| v.as_str()) {
                    Some("incremental") => ContextPolicy::Incremental,
                    Some("recent_messages") => ContextPolicy::RecentMessages,
                    Some("relevant") => ContextPolicy::Relevant,
                    Some("summarized") => ContextPolicy::Summarized,
                    _ => ContextPolicy::Full,
                };
                let token_budget = args
                    .get("token_budget")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(8192);
                let compiled = self
                    .runtime
                    .compile_context(
                        sid,
                        None,
                        CompileOptions {
                            target_provider,
                            policy,
                            token_budget,
                            relevance_query: args
                                .get("query")
                                .and_then(|v| v.as_str())
                                .map(str::to_string),
                            ..Default::default()
                        },
                    )
                    .await
                    .map_err(|e| (-32000, e.to_string()))?;
                serde_json::to_value(compiled).unwrap()
            }
            "list_memory" => {
                let sid = args
                    .get("session_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                let entries = if let Some(q) = args.get("query").and_then(|v| v.as_str()) {
                    self.runtime.storage.search_memory_fts(q).await
                } else {
                    self.runtime.storage.list_memory(sid, None).await
                }
                .map_err(|e| (-32000, e.to_string()))?;
                // Never expose local_only / restricted memory via MCP
                let safe: Vec<_> = entries
                    .into_iter()
                    .filter(|m| m.enabled && m.privacy_level == "shared")
                    .collect();
                json!({ "memory": safe })
            }
            "add_memory" => {
                if args.get("authorized").and_then(|v| v.as_bool()) != Some(true) {
                    return Err((
                        -32001,
                        "Explicit user authorization required: pass authorized=true".into(),
                    ));
                }
                let sid = args
                    .get("session_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                let title = args
                    .get("title")
                    .and_then(|v| v.as_str())
                    .ok_or((-32602, "missing title".to_string()))?;
                let content = args
                    .get("content")
                    .and_then(|v| v.as_str())
                    .ok_or((-32602, "missing content".to_string()))?;
                let scope = args
                    .get("scope")
                    .and_then(|v| v.as_str())
                    .unwrap_or("session");
                let category = args
                    .get("category")
                    .and_then(|v| v.as_str())
                    .unwrap_or("fact");
                let entry = self
                    .runtime
                    .storage
                    .create_memory(
                        sid, None, scope, category, title, content, "mcp", "shared", None,
                    )
                    .await
                    .map_err(|e| (-32000, e.to_string()))?;
                json!({ "memory": entry })
            }
            "list_artifacts" => {
                let sid = args
                    .get("session_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                let arts = self
                    .runtime
                    .storage
                    .list_artifacts(sid)
                    .await
                    .map_err(|e| (-32000, e.to_string()))?;
                json!({ "artifacts": arts })
            }
            "read_artifact" => {
                let aid = parse_uuid_arg(&args, "artifact_id")?;
                let (rec, bytes) = self
                    .runtime
                    .read_artifact_bytes(aid)
                    .await
                    .map_err(|e| (-32000, e.to_string()))?;
                if rec
                    .access_policy
                    .get("allow_cross_provider")
                    .and_then(|v| v.as_bool())
                    == Some(false)
                {
                    return Err((-32001, "artifact access denied by access policy".into()));
                }
                let text = String::from_utf8(bytes.clone()).ok();
                json!({
                    "artifact": rec,
                    "text": text,
                    "content_base64": if text.is_none() { Some(BASE64.encode(&bytes)) } else { None }
                })
            }
            "list_providers" => {
                let providers = self
                    .runtime
                    .list_providers()
                    .await
                    .map_err(|e| (-32000, e.to_string()))?;
                json!({ "providers": providers })
            }
            "create_branch" => {
                let sid = parse_uuid_arg(&args, "session_id")?;
                let name = args
                    .get("name")
                    .and_then(|v| v.as_str())
                    .ok_or((-32602, "missing branch name".to_string()))?;
                let sess = self
                    .runtime
                    .storage
                    .get_session(sid)
                    .await
                    .map_err(|e| (-32000, e.to_string()))?;
                let fork_msg = args
                    .get("fork_message_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| Uuid::parse_str(s).ok());
                let branch = self
                    .runtime
                    .storage
                    .create_branch(sid, name, sess.active_branch_id, fork_msg)
                    .await
                    .map_err(|e| (-32000, e.to_string()))?;
                json!({ "branch": branch })
            }
            other => return Err((-32602, format!("Unknown MCP tool: {other}"))),
        };

        Ok(json!({
            "content": [{
                "type": "text",
                "text": serde_json::to_string_pretty(&out).unwrap()
            }]
        }))
    }
}

fn parse_uuid_arg(args: &Value, key: &str) -> Result<Uuid, (i32, String)> {
    let raw = args
        .get(key)
        .and_then(|v| v.as_str())
        .ok_or((-32602, format!("missing required parameter `{key}`")))?;
    Uuid::parse_str(raw).map_err(|_| (-32602, format!("invalid UUID for `{key}`")))
}

fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "list_sessions",
            "description": "List authorized active SessionMesh universal sessions.",
            "inputSchema": {
                "type": "object",
                "properties": { "query": { "type": "string" } }
            }
        }),
        json!({
            "name": "get_session_context",
            "description": "Read non-excluded conversation history for a universal session.",
            "inputSchema": {
                "type": "object",
                "required": ["session_id"],
                "properties": { "session_id": { "type": "string" } }
            }
        }),
        json!({
            "name": "search_messages",
            "description": "Search captured messages across authorized universal sessions.",
            "inputSchema": {
                "type": "object",
                "required": ["query"],
                "properties": {
                    "query": { "type": "string" },
                    "session_id": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "compile_context",
            "description": "Compile a provider-compatible context package with prompt-injection boundaries and token budgeting.",
            "inputSchema": {
                "type": "object",
                "required": ["session_id"],
                "properties": {
                    "session_id": { "type": "string" },
                    "target_provider": { "type": "string" },
                    "policy": { "type": "string", "enum": ["full", "incremental", "recent_messages", "relevant", "summarized"] },
                    "token_budget": { "type": "integer" },
                    "query": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "list_memory",
            "description": "Read shared provider-independent memory entries (supports FTS5 query).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "session_id": { "type": "string" },
                    "query": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "add_memory",
            "description": "Add a shared memory entry (requires explicit authorized=true).",
            "inputSchema": {
                "type": "object",
                "required": ["title", "content", "authorized"],
                "properties": {
                    "session_id": { "type": "string" },
                    "title": { "type": "string" },
                    "content": { "type": "string" },
                    "scope": { "type": "string" },
                    "category": { "type": "string" },
                    "authorized": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "list_artifacts",
            "description": "List content-addressable artifacts attached to a session.",
            "inputSchema": {
                "type": "object",
                "properties": { "session_id": { "type": "string" } }
            }
        }),
        json!({
            "name": "read_artifact",
            "description": "Read a permitted artifact by UUID (no arbitrary filesystem access).",
            "inputSchema": {
                "type": "object",
                "required": ["artifact_id"],
                "properties": { "artifact_id": { "type": "string" } }
            }
        }),
        json!({
            "name": "list_providers",
            "description": "Inspect registered AI providers and their explicit capability matrix.",
            "inputSchema": { "type": "object", "properties": {} }
        }),
        json!({
            "name": "create_branch",
            "description": "Fork a new non-destructive conversation branch in a universal session.",
            "inputSchema": {
                "type": "object",
                "required": ["session_id", "name"],
                "properties": {
                    "session_id": { "type": "string" },
                    "name": { "type": "string" },
                    "fork_message_id": { "type": "string" }
                }
            }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mcp_lists_tools_and_enforces_memory_authorization() {
        let tmp = tempfile::tempdir().unwrap();
        let rt = SessionMeshRuntime::open(tmp.path()).await.unwrap();
        let server = McpServer::new(rt);

        let list = server
            .handle_request(JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(1)),
                method: "tools/list".into(),
                params: json!({}),
            })
            .await
            .unwrap();
        assert_eq!(list.result.unwrap()["tools"].as_array().unwrap().len(), 10);

        let denied = server
            .handle_request(JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(2)),
                method: "tools/call".into(),
                params: json!({
                    "name": "add_memory",
                    "arguments": { "title": "t", "content": "c", "authorized": false }
                }),
            })
            .await
            .unwrap();
        assert!(denied.error.is_some());
    }
}
