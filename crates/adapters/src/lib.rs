use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sessionmesh_protocol::{
    CompiledContext, ProviderCapabilities, ProviderDescriptor, ProviderKind,
};
use sessionmesh_security::CredentialVault;
use std::collections::BTreeMap;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::mpsc;

#[derive(Debug, Error)]
pub enum AdapterError {
    #[error("provider not found: {0}")]
    NotFound(String),
    #[error("provider `{0}` is not configured (missing API key or endpoint)")]
    NotConfigured(String),
    #[error("capability `{capability}` is unsupported by provider `{provider}`")]
    UnsupportedCapability {
        provider: String,
        capability: String,
    },
    #[error("upstream HTTP error ({status}): {body}")]
    UpstreamHttp { status: u16, body: String },
    #[error("network/transport error: {0}")]
    Transport(#[from] reqwest::Error),
    #[error("invalid response payload: {0}")]
    InvalidResponse(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderInvocationRequest {
    pub provider_id: String,
    pub model: Option<String>,
    pub user_prompt: String,
    pub compiled_context: CompiledContext,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderInvocationResponse {
    pub provider_id: String,
    pub model_id: String,
    pub text: String,
    pub actual_input_tokens: Option<u64>,
    pub actual_output_tokens: Option<u64>,
    pub finish_reason: Option<String>,
}

#[async_trait]
pub trait ProviderAdapter: Send + Sync {
    fn descriptor(&self, vault: &CredentialVault) -> ProviderDescriptor;

    async fn invoke(
        &self,
        req: &ProviderInvocationRequest,
        vault: &CredentialVault,
        delta_tx: Option<mpsc::Sender<String>>,
    ) -> Result<ProviderInvocationResponse, AdapterError>;
}

/// Capability negotiation result explaining what a provider can and cannot do.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityNegotiationResult {
    pub provider_id: String,
    pub required_capabilities: Vec<String>,
    pub supported: bool,
    pub missing_capabilities: Vec<String>,
    pub fallback_mode: String,
}

pub fn negotiate_capabilities(
    desc: &ProviderDescriptor,
    required: &[&str],
) -> CapabilityNegotiationResult {
    let caps = &desc.capabilities;
    let mut missing = Vec::new();
    for &req in required {
        let has = match req {
            "transcript_capture" => caps.transcript_capture,
            "user_message_capture" => caps.user_message_capture,
            "assistant_message_capture" => caps.assistant_message_capture,
            "streaming_capture" => caps.streaming_capture,
            "native_conversation_identification" => caps.native_conversation_identification,
            "native_message_identification" => caps.native_message_identification,
            "context_preparation" => caps.context_preparation,
            "context_submission" => caps.context_submission,
            "conversation_history_retrieval" => caps.conversation_history_retrieval,
            "attachment_access" => caps.attachment_access,
            "artifact_transfer" => caps.artifact_transfer,
            "native_history_import" => caps.native_history_import,
            "native_history_mutation" => caps.native_history_mutation,
            "official_api_support" => caps.official_api_support,
            "offline_support" => caps.offline_support,
            _ => false,
        };
        if !has {
            missing.push(req.to_string());
        }
    }
    let fallback_mode = if missing.is_empty() {
        "full".to_string()
    } else if caps.context_preparation {
        "assisted_context_preparation".to_string()
    } else {
        "manual_copy_handoff".to_string()
    };
    CapabilityNegotiationResult {
        provider_id: desc.provider_id.clone(),
        required_capabilities: required.iter().map(|s| (*s).to_string()).collect(),
        supported: missing.is_empty(),
        missing_capabilities: missing,
        fallback_mode,
    }
}

fn resolve_secret_or_env(
    vault: &CredentialVault,
    vault_key: &str,
    env_var: &str,
) -> Option<String> {
    if let Ok(Some(v)) = vault.get_secret(vault_key) {
        if !v.trim().is_empty() {
            return Some(v);
        }
    }
    std::env::var(env_var).ok().filter(|v| !v.trim().is_empty())
}

// ---- Browser Adapter Descriptors (Honest capability declarations) ----

pub struct BrowserAdapterDescriptor {
    pub provider_id: &'static str,
    pub display_name: &'static str,
    pub base_url: &'static str,
    pub notes: &'static str,
}

#[async_trait]
impl ProviderAdapter for BrowserAdapterDescriptor {
    fn descriptor(&self, _vault: &CredentialVault) -> ProviderDescriptor {
        ProviderDescriptor {
            provider_id: self.provider_id.to_string(),
            display_name: self.display_name.to_string(),
            kind: ProviderKind::Browser,
            enabled: true,
            configured: true,
            base_url: Some(self.base_url.to_string()),
            default_model: None,
            models: vec![],
            capabilities: ProviderCapabilities {
                transcript_capture: true,
                user_message_capture: true,
                assistant_message_capture: true,
                streaming_capture: true,
                native_conversation_identification: true,
                native_message_identification: true,
                context_preparation: true,
                context_submission: false, // Never auto-submit in browser by default
                conversation_history_retrieval: false,
                attachment_access: true,
                artifact_transfer: false,
                native_history_import: false,
                native_history_mutation: false,
                official_api_support: false,
                offline_support: true, // Extension queues events in IndexedDB when runtime offline
            },
            notes: self.notes.to_string(),
        }
    }

    async fn invoke(
        &self,
        _req: &ProviderInvocationRequest,
        _vault: &CredentialVault,
        _delta_tx: Option<mpsc::Sender<String>>,
    ) -> Result<ProviderInvocationResponse, AdapterError> {
        Err(AdapterError::UnsupportedCapability {
            provider: self.provider_id.to_string(),
            capability: "official_api_support (browser adapters prepare context via extension sidebar; use an official API adapter for direct workspace invocation)".to_string(),
        })
    }
}

// ---- Official OpenAI API Adapter ----

pub struct OpenAiApiAdapter {
    client: Client,
    provider_id: String,
    display_name: String,
    kind: ProviderKind,
    default_base_url: String,
    vault_key: String,
    env_key: String,
    base_url_env: Option<String>,
    models: Vec<String>,
}

impl OpenAiApiAdapter {
    pub fn official() -> Self {
        Self {
            client: Client::new(),
            provider_id: "openai-api".to_string(),
            display_name: "OpenAI Official API".to_string(),
            kind: ProviderKind::OfficialApi,
            default_base_url: "https://api.openai.com/v1".to_string(),
            vault_key: "openai_api_key".to_string(),
            env_key: "OPENAI_API_KEY".to_string(),
            base_url_env: None,
            models: vec![
                "gpt-4o".into(),
                "gpt-4o-mini".into(),
                "o3-mini".into(),
                "gpt-4.1".into(),
            ],
        }
    }

    pub fn github_models() -> Self {
        Self {
            client: Client::new(),
            provider_id: "github-models-api".to_string(),
            display_name: "GitHub Models / Copilot API".to_string(),
            kind: ProviderKind::OfficialApi,
            default_base_url: "https://models.github.ai/inference".to_string(),
            vault_key: "github_models_token".to_string(),
            env_key: "GITHUB_MODELS_TOKEN".to_string(),
            base_url_env: None,
            models: vec![
                "openai/gpt-4.1".into(),
                "openai/gpt-4o".into(),
                "openai/gpt-4o-mini".into(),
                "openai/o3-mini".into(),
            ],
        }
    }

    pub fn compatible() -> Self {
        Self {
            client: Client::new(),
            provider_id: "openai-compatible".to_string(),
            display_name: "OpenAI-Compatible Endpoint".to_string(),
            kind: ProviderKind::LocalApi,
            default_base_url: "http://127.0.0.1:1234/v1".to_string(),
            vault_key: "openai_compat_api_key".to_string(),
            env_key: "OPENAI_COMPAT_API_KEY".to_string(),
            base_url_env: Some("OPENAI_COMPAT_BASE_URL".to_string()),
            models: vec!["local-model".into()],
        }
    }

    fn base_url(&self, vault: &CredentialVault) -> String {
        if let Some(ref env_var) = self.base_url_env {
            if let Ok(Some(u)) = vault.get_secret("openai_compat_base_url") {
                if !u.trim().is_empty() {
                    return u.trim_end_matches('/').to_string();
                }
            }
            if let Ok(u) = std::env::var(env_var) {
                if !u.trim().is_empty() {
                    return u.trim_end_matches('/').to_string();
                }
            }
        }
        self.default_base_url.clone()
    }
}

#[async_trait]
impl ProviderAdapter for OpenAiApiAdapter {
    fn descriptor(&self, vault: &CredentialVault) -> ProviderDescriptor {
        let has_key = resolve_secret_or_env(vault, &self.vault_key, &self.env_key).is_some();
        let configured = if self.kind == ProviderKind::LocalApi {
            true
        } else {
            has_key
        };
        ProviderDescriptor {
            provider_id: self.provider_id.clone(),
            display_name: self.display_name.clone(),
            kind: self.kind,
            enabled: true,
            configured,
            base_url: Some(self.base_url(vault)),
            default_model: self.models.first().cloned(),
            models: self.models.clone(),
            capabilities: ProviderCapabilities {
                transcript_capture: true,
                user_message_capture: true,
                assistant_message_capture: true,
                streaming_capture: true,
                native_conversation_identification: false,
                native_message_identification: true,
                context_preparation: true,
                context_submission: true,
                conversation_history_retrieval: false,
                attachment_access: true,
                artifact_transfer: true,
                native_history_import: false,
                native_history_mutation: false,
                official_api_support: true,
                offline_support: self.kind == ProviderKind::LocalApi,
            },
            notes: if self.kind == ProviderKind::LocalApi {
                "Connects to LM Studio, vLLM, OpenRouter, or any OpenAI-compatible /v1/chat/completions endpoint.".into()
            } else {
                "Official OpenAI Chat Completions API with SSE streaming.".into()
            },
        }
    }

    async fn invoke(
        &self,
        req: &ProviderInvocationRequest,
        vault: &CredentialVault,
        delta_tx: Option<mpsc::Sender<String>>,
    ) -> Result<ProviderInvocationResponse, AdapterError> {
        let api_key = resolve_secret_or_env(vault, &self.vault_key, &self.env_key);
        if self.kind == ProviderKind::OfficialApi && api_key.is_none() {
            return Err(AdapterError::NotConfigured(self.provider_id.clone()));
        }

        let model = req
            .model
            .clone()
            .or_else(|| self.models.first().cloned())
            .unwrap_or_else(|| "gpt-4o-mini".into());

        let mut messages = req
            .compiled_context
            .provider_payload
            .get("messages")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        messages.push(serde_json::json!({
            "role": "user",
            "content": req.user_prompt
        }));

        let stream = delta_tx.is_some();
        let mut body = serde_json::json!({
            "model": model,
            "messages": messages,
            "stream": stream
        });
        if let Some(mt) = req.max_tokens {
            body["max_tokens"] = serde_json::json!(mt);
        }
        if let Some(temp) = req.temperature {
            body["temperature"] = serde_json::json!(temp);
        }

        let url = format!("{}/chat/completions", self.base_url(vault));
        let mut http_req = self.client.post(&url).json(&body);
        if let Some(key) = api_key {
            http_req = http_req.bearer_auth(key);
        }
        let resp = http_req.send().await?;
        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(AdapterError::UpstreamHttp {
                status: status.as_u16(),
                body: err_body,
            });
        }

        if let Some(tx) = delta_tx {
            let mut full_text = String::new();
            let mut byte_stream = resp.bytes_stream();
            let mut buffer = String::new();
            let mut finish_reason = None;
            while let Some(chunk) = byte_stream.next().await {
                let bytes = chunk?;
                buffer.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(idx) = buffer.find('\n') {
                    let line = buffer[..idx].trim().to_string();
                    buffer.drain(..=idx);
                    if let Some(data) = line.strip_prefix("data: ") {
                        if data == "[DONE]" {
                            continue;
                        }
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(data) {
                            if let Some(delta) = val["choices"][0]["delta"]["content"].as_str() {
                                full_text.push_str(delta);
                                let _ = tx.send(delta.to_string()).await;
                            }
                            if let Some(fr) = val["choices"][0]["finish_reason"].as_str() {
                                finish_reason = Some(fr.to_string());
                            }
                        }
                    }
                }
            }
            return Ok(ProviderInvocationResponse {
                provider_id: self.provider_id.clone(),
                model_id: model,
                text: full_text,
                actual_input_tokens: None,
                actual_output_tokens: None,
                finish_reason,
            });
        }

        let val: serde_json::Value = resp.json().await?;
        let text = val["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_string();
        Ok(ProviderInvocationResponse {
            provider_id: self.provider_id.clone(),
            model_id: model,
            text,
            actual_input_tokens: val["usage"]["prompt_tokens"].as_u64(),
            actual_output_tokens: val["usage"]["completion_tokens"].as_u64(),
            finish_reason: val["choices"][0]["finish_reason"]
                .as_str()
                .map(str::to_string),
        })
    }
}

// ---- Official Anthropic Messages API Adapter ----

pub struct AnthropicApiAdapter {
    client: Client,
}

impl AnthropicApiAdapter {
    pub fn new() -> Self {
        Self {
            client: Client::new(),
        }
    }
}

impl Default for AnthropicApiAdapter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ProviderAdapter for AnthropicApiAdapter {
    fn descriptor(&self, vault: &CredentialVault) -> ProviderDescriptor {
        let configured =
            resolve_secret_or_env(vault, "anthropic_api_key", "ANTHROPIC_API_KEY").is_some();
        ProviderDescriptor {
            provider_id: "anthropic-api".into(),
            display_name: "Anthropic Official API".into(),
            kind: ProviderKind::OfficialApi,
            enabled: true,
            configured,
            base_url: Some("https://api.anthropic.com/v1".into()),
            default_model: Some("claude-sonnet-4-20250514".into()),
            models: vec![
                "claude-sonnet-4-20250514".into(),
                "claude-3-7-sonnet-latest".into(),
                "claude-3-5-haiku-latest".into(),
            ],
            capabilities: ProviderCapabilities {
                transcript_capture: true,
                user_message_capture: true,
                assistant_message_capture: true,
                streaming_capture: true,
                native_conversation_identification: false,
                native_message_identification: true,
                context_preparation: true,
                context_submission: true,
                conversation_history_retrieval: false,
                attachment_access: true,
                artifact_transfer: true,
                native_history_import: false,
                native_history_mutation: false,
                official_api_support: true,
                offline_support: false,
            },
            notes: "Official Anthropic Messages API (/v1/messages) with SSE streaming.".into(),
        }
    }

    async fn invoke(
        &self,
        req: &ProviderInvocationRequest,
        vault: &CredentialVault,
        delta_tx: Option<mpsc::Sender<String>>,
    ) -> Result<ProviderInvocationResponse, AdapterError> {
        let api_key = resolve_secret_or_env(vault, "anthropic_api_key", "ANTHROPIC_API_KEY")
            .ok_or_else(|| AdapterError::NotConfigured("anthropic-api".into()))?;

        let model = req
            .model
            .clone()
            .unwrap_or_else(|| "claude-sonnet-4-20250514".into());
        let system = req
            .compiled_context
            .provider_payload
            .get("system")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut messages = req
            .compiled_context
            .provider_payload
            .get("messages")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        messages.push(serde_json::json!({
            "role": "user",
            "content": req.user_prompt
        }));

        let body = serde_json::json!({
            "model": model,
            "max_tokens": req.max_tokens.unwrap_or(2048),
            "system": system,
            "messages": messages,
            "stream": delta_tx.is_some()
        });

        let resp = self
            .client
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(AdapterError::UpstreamHttp {
                status: status.as_u16(),
                body: err_body,
            });
        }

        if let Some(tx) = delta_tx {
            let mut full_text = String::new();
            let mut stream = resp.bytes_stream();
            let mut buf = String::new();
            while let Some(chunk) = stream.next().await {
                buf.push_str(&String::from_utf8_lossy(&chunk?));
                while let Some(idx) = buf.find('\n') {
                    let line = buf[..idx].trim().to_string();
                    buf.drain(..=idx);
                    if let Some(data) = line.strip_prefix("data: ") {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(data) {
                            if val["type"] == "content_block_delta" {
                                if let Some(t) = val["delta"]["text"].as_str() {
                                    full_text.push_str(t);
                                    let _ = tx.send(t.to_string()).await;
                                }
                            }
                        }
                    }
                }
            }
            return Ok(ProviderInvocationResponse {
                provider_id: "anthropic-api".into(),
                model_id: model,
                text: full_text,
                actual_input_tokens: None,
                actual_output_tokens: None,
                finish_reason: Some("end_turn".into()),
            });
        }

        let val: serde_json::Value = resp.json().await?;
        let text = val["content"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|b| b["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_default();
        Ok(ProviderInvocationResponse {
            provider_id: "anthropic-api".into(),
            model_id: model,
            text,
            actual_input_tokens: val["usage"]["input_tokens"].as_u64(),
            actual_output_tokens: val["usage"]["output_tokens"].as_u64(),
            finish_reason: val["stop_reason"].as_str().map(str::to_string),
        })
    }
}

// ---- Official Google Gemini API Adapter ----

pub struct GeminiApiAdapter {
    client: Client,
}

impl GeminiApiAdapter {
    pub fn new() -> Self {
        Self {
            client: Client::new(),
        }
    }
}

impl Default for GeminiApiAdapter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ProviderAdapter for GeminiApiAdapter {
    fn descriptor(&self, vault: &CredentialVault) -> ProviderDescriptor {
        let configured = resolve_secret_or_env(vault, "gemini_api_key", "GEMINI_API_KEY").is_some();
        ProviderDescriptor {
            provider_id: "gemini-api".into(),
            display_name: "Google Gemini Official API".into(),
            kind: ProviderKind::OfficialApi,
            enabled: true,
            configured,
            base_url: Some("https://generativelanguage.googleapis.com/v1beta".into()),
            default_model: Some("gemini-2.5-flash".into()),
            models: vec![
                "gemini-2.5-flash".into(),
                "gemini-2.5-pro".into(),
                "gemini-2.0-flash".into(),
            ],
            capabilities: ProviderCapabilities {
                transcript_capture: true,
                user_message_capture: true,
                assistant_message_capture: true,
                streaming_capture: true,
                native_conversation_identification: false,
                native_message_identification: false,
                context_preparation: true,
                context_submission: true,
                conversation_history_retrieval: false,
                attachment_access: true,
                artifact_transfer: true,
                native_history_import: false,
                native_history_mutation: false,
                official_api_support: true,
                offline_support: false,
            },
            notes: "Official Google Gemini generateContent REST API.".into(),
        }
    }

    async fn invoke(
        &self,
        req: &ProviderInvocationRequest,
        vault: &CredentialVault,
        delta_tx: Option<mpsc::Sender<String>>,
    ) -> Result<ProviderInvocationResponse, AdapterError> {
        let api_key = resolve_secret_or_env(vault, "gemini_api_key", "GEMINI_API_KEY")
            .ok_or_else(|| AdapterError::NotConfigured("gemini-api".into()))?;
        let model = req
            .model
            .clone()
            .unwrap_or_else(|| "gemini-2.5-flash".into());
        let mut contents = req
            .compiled_context
            .provider_payload
            .get("contents")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        contents.push(serde_json::json!({
            "role": "user",
            "parts": [{ "text": req.user_prompt }]
        }));

        let mut body = serde_json::json!({ "contents": contents });
        if let Some(sys) = req
            .compiled_context
            .provider_payload
            .get("system_instruction")
        {
            body["system_instruction"] = sys.clone();
        }

        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
        );
        let resp = self
            .client
            .post(&url)
            .header("x-goog-api-key", api_key)
            .json(&body)
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(AdapterError::UpstreamHttp {
                status: status.as_u16(),
                body: err_body,
            });
        }
        let val: serde_json::Value = resp.json().await?;
        let text = val["candidates"][0]["content"]["parts"]
            .as_array()
            .map(|parts| {
                parts
                    .iter()
                    .filter_map(|p| p["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_default();
        if let Some(tx) = delta_tx {
            let _ = tx.send(text.clone()).await;
        }
        Ok(ProviderInvocationResponse {
            provider_id: "gemini-api".into(),
            model_id: model,
            text,
            actual_input_tokens: val["usageMetadata"]["promptTokenCount"].as_u64(),
            actual_output_tokens: val["usageMetadata"]["candidatesTokenCount"].as_u64(),
            finish_reason: val["candidates"][0]["finishReason"]
                .as_str()
                .map(str::to_string),
        })
    }
}

// ---- Local Ollama Adapter ----

pub struct OllamaAdapter {
    client: Client,
}

impl OllamaAdapter {
    pub fn new() -> Self {
        Self {
            client: Client::new(),
        }
    }

    fn base_url(&self, vault: &CredentialVault) -> String {
        if let Ok(Some(u)) = vault.get_secret("ollama_base_url") {
            if !u.trim().is_empty() {
                return u.trim_end_matches('/').to_string();
            }
        }
        std::env::var("OLLAMA_BASE_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:11434".to_string())
            .trim_end_matches('/')
            .to_string()
    }
}

impl Default for OllamaAdapter {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ProviderAdapter for OllamaAdapter {
    fn descriptor(&self, vault: &CredentialVault) -> ProviderDescriptor {
        ProviderDescriptor {
            provider_id: "ollama".into(),
            display_name: "Ollama (Local Models)".into(),
            kind: ProviderKind::LocalApi,
            enabled: true,
            configured: true,
            base_url: Some(self.base_url(vault)),
            default_model: Some("llama3.2".into()),
            models: vec!["llama3.2".into(), "qwen2.5-coder".into(), "mistral".into()],
            capabilities: ProviderCapabilities {
                transcript_capture: true,
                user_message_capture: true,
                assistant_message_capture: true,
                streaming_capture: true,
                native_conversation_identification: false,
                native_message_identification: false,
                context_preparation: true,
                context_submission: true,
                conversation_history_retrieval: false,
                attachment_access: true,
                artifact_transfer: true,
                native_history_import: false,
                native_history_mutation: false,
                official_api_support: true,
                offline_support: true,
            },
            notes: "Fully offline local inference via Ollama /api/chat with NDJSON streaming."
                .into(),
        }
    }

    async fn invoke(
        &self,
        req: &ProviderInvocationRequest,
        vault: &CredentialVault,
        delta_tx: Option<mpsc::Sender<String>>,
    ) -> Result<ProviderInvocationResponse, AdapterError> {
        let model = req.model.clone().unwrap_or_else(|| "llama3.2".into());
        let mut messages = req
            .compiled_context
            .provider_payload
            .get("messages")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        messages.push(serde_json::json!({
            "role": "user",
            "content": req.user_prompt
        }));

        let url = format!("{}/api/chat", self.base_url(vault));
        let resp = self
            .client
            .post(&url)
            .json(&serde_json::json!({
                "model": model,
                "messages": messages,
                "stream": delta_tx.is_some()
            }))
            .send()
            .await?;

        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(AdapterError::UpstreamHttp {
                status: status.as_u16(),
                body: err_body,
            });
        }

        if let Some(tx) = delta_tx {
            let mut full_text = String::new();
            let mut stream = resp.bytes_stream();
            let mut buf = String::new();
            let mut prompt_tokens = None;
            let mut eval_tokens = None;
            while let Some(chunk) = stream.next().await {
                buf.push_str(&String::from_utf8_lossy(&chunk?));
                while let Some(idx) = buf.find('\n') {
                    let line = buf[..idx].trim().to_string();
                    buf.drain(..=idx);
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&line) {
                        if let Some(delta) = val["message"]["content"].as_str() {
                            if !delta.is_empty() {
                                full_text.push_str(delta);
                                let _ = tx.send(delta.to_string()).await;
                            }
                        }
                        if val["done"].as_bool() == Some(true) {
                            prompt_tokens = val["prompt_eval_count"].as_u64();
                            eval_tokens = val["eval_count"].as_u64();
                        }
                    }
                }
            }
            return Ok(ProviderInvocationResponse {
                provider_id: "ollama".into(),
                model_id: model,
                text: full_text,
                actual_input_tokens: prompt_tokens,
                actual_output_tokens: eval_tokens,
                finish_reason: Some("stop".into()),
            });
        }

        let val: serde_json::Value = resp.json().await?;
        let text = val["message"]["content"].as_str().unwrap_or("").to_string();
        Ok(ProviderInvocationResponse {
            provider_id: "ollama".into(),
            model_id: model,
            text,
            actual_input_tokens: val["prompt_eval_count"].as_u64(),
            actual_output_tokens: val["eval_count"].as_u64(),
            finish_reason: Some("stop".into()),
        })
    }
}

// ---- Deterministic Local Fixture Adapter (Explicitly Labeled for Testing & Demos) ----

pub struct DeterministicFixtureAdapter {
    pub provider_id: &'static str,
    pub display_name: &'static str,
    pub model_name: &'static str,
}

#[async_trait]
impl ProviderAdapter for DeterministicFixtureAdapter {
    fn descriptor(&self, _vault: &CredentialVault) -> ProviderDescriptor {
        ProviderDescriptor {
            provider_id: self.provider_id.into(),
            display_name: self.display_name.into(),
            kind: ProviderKind::Fixture,
            enabled: true,
            configured: true,
            base_url: None,
            default_model: Some(self.model_name.into()),
            models: vec![self.model_name.into()],
            capabilities: ProviderCapabilities {
                transcript_capture: true,
                user_message_capture: true,
                assistant_message_capture: true,
                streaming_capture: true,
                native_conversation_identification: false,
                native_message_identification: true,
                context_preparation: true,
                context_submission: true,
                conversation_history_retrieval: false,
                attachment_access: false,
                artifact_transfer: false,
                native_history_import: false,
                native_history_mutation: false,
                official_api_support: false,
                offline_support: true,
            },
            notes: "Deterministic offline test fixture adapter (clearly labeled; not a live external LLM).".into(),
        }
    }

    async fn invoke(
        &self,
        req: &ProviderInvocationRequest,
        _vault: &CredentialVault,
        delta_tx: Option<mpsc::Sender<String>>,
    ) -> Result<ProviderInvocationResponse, AdapterError> {
        let history_count = req.compiled_context.included_messages.len();
        let rev_short =
            &req.compiled_context.revision_hash[..8.min(req.compiled_context.revision_hash.len())];
        let full = format!(
            "[Deterministic Fixture: {}] Received prompt ({} chars) with {} compiled context messages (rev:{}). Continuing session: {}",
            self.display_name,
            req.user_prompt.len(),
            history_count,
            rev_short,
            req.user_prompt
        );
        if let Some(tx) = delta_tx {
            for chunk in full.split(' ') {
                let _ = tx.send(format!("{chunk} ")).await;
            }
        }
        Ok(ProviderInvocationResponse {
            provider_id: self.provider_id.into(),
            model_id: req.model.clone().unwrap_or_else(|| self.model_name.into()),
            text: full,
            actual_input_tokens: Some(req.compiled_context.estimated_tokens),
            actual_output_tokens: Some(32),
            finish_reason: Some("fixture_complete".into()),
        })
    }
}

pub struct ProviderRegistry {
    adapters: BTreeMap<String, Arc<dyn ProviderAdapter>>,
}

impl ProviderRegistry {
    pub fn with_defaults() -> Self {
        let mut reg = Self {
            adapters: BTreeMap::new(),
        };
        reg.register(Arc::new(BrowserAdapterDescriptor {
            provider_id: "chatgpt-web",
            display_name: "ChatGPT Web (Browser Extension)",
            base_url: "https://chatgpt.com",
            notes:
                "Captures visible DOM transcript & prepares context in editor without auto-submit.",
        }));
        reg.register(Arc::new(BrowserAdapterDescriptor {
            provider_id: "claude-web",
            display_name: "Claude Web (Browser Extension)",
            base_url: "https://claude.ai",
            notes:
                "Captures visible DOM transcript & prepares context in editor without auto-submit.",
        }));
        reg.register(Arc::new(BrowserAdapterDescriptor {
            provider_id: "gemini-web",
            display_name: "Google Gemini Web (Browser Extension)",
            base_url: "https://gemini.google.com",
            notes:
                "Captures visible DOM transcript & prepares context in editor without auto-submit.",
        }));
        reg.register(Arc::new(BrowserAdapterDescriptor {
            provider_id: "copilot-web",
            display_name: "Microsoft / GitHub Copilot Web (Browser Extension)",
            base_url: "https://copilot.microsoft.com",
            notes: "Captures visible DOM transcript on copilot.microsoft.com and github.com/copilot without auto-submit.",
        }));
        reg.register(Arc::new(OpenAiApiAdapter::official()));
        reg.register(Arc::new(OpenAiApiAdapter::github_models()));
        reg.register(Arc::new(AnthropicApiAdapter::new()));
        reg.register(Arc::new(GeminiApiAdapter::new()));
        reg.register(Arc::new(OllamaAdapter::new()));
        reg.register(Arc::new(OpenAiApiAdapter::compatible()));
        reg.register(Arc::new(DeterministicFixtureAdapter {
            provider_id: "fixture-alpha",
            display_name: "Fixture Provider Alpha (Simulated)",
            model_name: "fixture-alpha-v1",
        }));
        reg.register(Arc::new(DeterministicFixtureAdapter {
            provider_id: "fixture-beta",
            display_name: "Fixture Provider Beta (Simulated)",
            model_name: "fixture-beta-v1",
        }));
        reg
    }

    pub fn register(&mut self, adapter: Arc<dyn ProviderAdapter>) {
        // Use a dummy lookup key by invoking a lightweight helper or keeping provider_id on insert
        // We compute descriptor using a temporary key-free read via provider_id below
        let tmp_dir = std::env::temp_dir().join("sessionmesh-registry-init");
        if let Ok(vault) = CredentialVault::open(&tmp_dir) {
            let id = adapter.descriptor(&vault).provider_id;
            self.adapters.insert(id, adapter);
        }
    }

    pub fn get(&self, provider_id: &str) -> Option<Arc<dyn ProviderAdapter>> {
        self.adapters.get(provider_id).cloned()
    }

    pub fn list_descriptors(&self, vault: &CredentialVault) -> Vec<ProviderDescriptor> {
        self.adapters
            .values()
            .map(|a| a.descriptor(vault))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_negotiation_accurately_reports_browser_boundaries() {
        let tmp = tempfile::tempdir().unwrap();
        let vault = CredentialVault::open(tmp.path()).unwrap();
        let reg = ProviderRegistry::with_defaults();
        let claude = reg.get("claude-web").unwrap().descriptor(&vault);
        let neg = negotiate_capabilities(
            &claude,
            &[
                "transcript_capture",
                "context_preparation",
                "native_history_mutation",
            ],
        );
        assert!(!neg.supported);
        assert_eq!(neg.missing_capabilities, vec!["native_history_mutation"]);
        assert_eq!(neg.fallback_mode, "assisted_context_preparation");
    }
}
