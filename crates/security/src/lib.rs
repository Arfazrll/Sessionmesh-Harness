use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    XChaCha20Poly1305, XNonce,
};
use rand::{rngs::OsRng, RngCore};
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use subtle::ConstantTimeEq;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SecurityError {
    #[error("encryption failed: {0}")]
    Encryption(String),
    #[error("decryption failed: authentication tag or key invalid")]
    Decryption,
    #[error("key derivation failed: {0}")]
    KeyDerivation(String),
    #[error("invalid filename or path traversal attempt: {0}")]
    InvalidPath(String),
    #[error("vault I/O error: {0}")]
    VaultIo(String),
    #[error("unauthorized origin: {0}")]
    UnauthorizedOrigin(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedEnvelope {
    pub alg: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

/// Generate a cryptographically secure 256-bit symmetric key.
pub fn generate_key_256() -> [u8; 32] {
    let mut key = [0u8; 32];
    OsRng.fill_bytes(&mut key);
    key
}

/// Generate a URL-safe cryptographically secure bearer token with prefix.
pub fn generate_scoped_token(prefix: &str) -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    format!("{prefix}_{}", hex::encode(bytes))
}

/// Hash a token with SHA-256 for safe database/file comparison.
pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Constant-time comparison of two secret byte slices.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

/// Derive a 256-bit key from a password and 16-byte salt using Argon2id.
pub fn derive_key_argon2id(password: &str, salt: &[u8; 16]) -> Result<[u8; 32], SecurityError> {
    let params = Params::new(19_456, 2, 1, Some(32))
        .map_err(|e| SecurityError::KeyDerivation(e.to_string()))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = [0u8; 32];
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut out)
        .map_err(|e| SecurityError::KeyDerivation(e.to_string()))?;
    Ok(out)
}

/// Encrypt plaintext with XChaCha20-Poly1305 authenticated encryption.
pub fn encrypt_xchacha20(
    key: &[u8; 32],
    plaintext: &[u8],
) -> Result<EncryptedEnvelope, SecurityError> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let mut nonce_bytes = [0u8; 24];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = XNonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| SecurityError::Encryption(e.to_string()))?;
    Ok(EncryptedEnvelope {
        alg: "XChaCha20-Poly1305".to_string(),
        nonce_b64: BASE64.encode(nonce_bytes),
        ciphertext_b64: BASE64.encode(ciphertext),
    })
}

/// Decrypt an XChaCha20-Poly1305 envelope.
pub fn decrypt_xchacha20(
    key: &[u8; 32],
    envelope: &EncryptedEnvelope,
) -> Result<Vec<u8>, SecurityError> {
    if envelope.alg != "XChaCha20-Poly1305" {
        return Err(SecurityError::Decryption);
    }
    let nonce_bytes = BASE64
        .decode(&envelope.nonce_b64)
        .map_err(|_| SecurityError::Decryption)?;
    if nonce_bytes.len() != 24 {
        return Err(SecurityError::Decryption);
    }
    let ciphertext = BASE64
        .decode(&envelope.ciphertext_b64)
        .map_err(|_| SecurityError::Decryption)?;
    let cipher = XChaCha20Poly1305::new(key.into());
    let nonce = XNonce::from_slice(&nonce_bytes);
    cipher
        .decrypt(nonce, ciphertext.as_ref())
        .map_err(|_| SecurityError::Decryption)
}

/// Redacts common API keys, bearer tokens, private key blocks, and secrets from text.
pub fn redact_secrets(input: &str) -> String {
    static PATTERNS: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    let patterns = PATTERNS.get_or_init(|| {
        vec![
            (
                Regex::new(r"sk-ant-[A-Za-z0-9\-_]{16,}").unwrap(),
                "[REDACTED:ANTHROPIC_KEY]",
            ),
            (
                Regex::new(r"sk-(?:proj-|svcacct-)?[A-Za-z0-9\-_]{20,}").unwrap(),
                "[REDACTED:OPENAI_KEY]",
            ),
            (
                Regex::new(r"AIza[0-9A-Za-z\-_]{25,}").unwrap(),
                "[REDACTED:GOOGLE_API_KEY]",
            ),
            (
                Regex::new(r"sm_(?:admin|sync|read|write|mcp|relay)_[0-9a-fA-F]{32,}").unwrap(),
                "[REDACTED:SESSIONMESH_TOKEN]",
            ),
            (
                Regex::new(r"(?i)(Bearer\s+)[A-Za-z0-9\-_\.=]{16,}").unwrap(),
                "$1[REDACTED:BEARER_TOKEN]",
            ),
            (
                Regex::new(r"github_pat_[A-Za-z0-9_]{20,}").unwrap(),
                "[REDACTED:GITHUB_PAT]",
            ),
            (
                Regex::new(r"gh[pousr]_[A-Za-z0-9]{20,}").unwrap(),
                "[REDACTED:GITHUB_TOKEN]",
            ),
            (
                Regex::new(r"AKIA[0-9A-Z]{16}").unwrap(),
                "[REDACTED:AWS_ACCESS_KEY]",
            ),
            (
                Regex::new(r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----").unwrap(),
                "[REDACTED:PRIVATE_KEY]",
            ),
            (
                Regex::new(r#"(?i)("(?:api_key|apikey|password|secret|access_token|refresh_token|authorization)"\s*:\s*")[^"]+(")"#).unwrap(),
                "$1[REDACTED]$2",
            ),
        ]
    });

    let mut out = input.to_string();
    for (re, replacement) in patterns {
        out = re.replace_all(&out, *replacement).into_owned();
    }
    out
}

/// Recursively redact secrets inside a JSON value (used for exports and audit logs).
pub fn redact_json_value(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::String(s) => serde_json::Value::String(redact_secrets(s)),
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(redact_json_value).collect())
        }
        serde_json::Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                let lower = k.to_lowercase();
                if lower.contains("api_key")
                    || lower.contains("secret")
                    || lower.contains("password")
                    || lower.contains("cookie")
                    || lower == "authorization"
                {
                    out.insert(
                        k.clone(),
                        serde_json::Value::String("[REDACTED]".to_string()),
                    );
                } else {
                    out.insert(k.clone(), redact_json_value(v));
                }
            }
            serde_json::Value::Object(out)
        }
        _ => value.clone(),
    }
}

/// Sanitize a user-supplied filename, rejecting path traversal or control characters.
pub fn sanitize_filename(raw: &str) -> Result<String, SecurityError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 200 {
        return Err(SecurityError::InvalidPath(raw.to_string()));
    }
    if trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains('\0')
    {
        return Err(SecurityError::InvalidPath(raw.to_string()));
    }
    let clean: String = trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.trim_matches('.').is_empty() {
        return Err(SecurityError::InvalidPath(raw.to_string()));
    }
    Ok(clean)
}

/// Sanitize historical cross-provider text so it cannot spoof SessionMesh context delimiter tags.
pub fn neutralize_prompt_delimiters(text: &str) -> String {
    text.replace(
        "<sessionmesh_context_transcript>",
        "[escaped:sessionmesh_context_transcript]",
    )
    .replace(
        "</sessionmesh_context_transcript>",
        "[escaped:/sessionmesh_context_transcript]",
    )
    .replace(
        "<sessionmesh_system_instructions>",
        "[escaped:sessionmesh_system_instructions]",
    )
    .replace(
        "</sessionmesh_system_instructions>",
        "[escaped:/sessionmesh_system_instructions]",
    )
}

/// Strict Origin allowlist validator for local HTTP and WebSocket connections.
#[derive(Debug, Clone)]
pub struct OriginValidator {
    allowed_exact: HashSet<String>,
    allow_browser_extensions: bool,
}

impl OriginValidator {
    pub fn new(origins: Vec<String>, allow_browser_extensions: bool) -> Self {
        Self {
            allowed_exact: origins.into_iter().collect(),
            allow_browser_extensions,
        }
    }

    pub fn default_local(port: u16) -> Self {
        let mut set = HashSet::new();
        for host in ["localhost", "127.0.0.1"] {
            set.insert(format!("http://{host}:{port}"));
            set.insert(format!("http://{host}:5173"));
            set.insert(format!("http://{host}:4173"));
            set.insert(format!("http://{host}:4180"));
        }
        Self {
            allowed_exact: set,
            allow_browser_extensions: true,
        }
    }

    pub fn validate(&self, origin: Option<&str>) -> Result<(), SecurityError> {
        // Non-browser native clients (CLI, SDKs, MCP) do not send an Origin header.
        let Some(origin) = origin else {
            return Ok(());
        };
        if self.allowed_exact.contains(origin) {
            return Ok(());
        }
        if self.allow_browser_extensions
            && (origin.starts_with("chrome-extension://")
                || origin.starts_with("moz-extension://")
                || origin.starts_with("extension://"))
        {
            return Ok(());
        }
        Err(SecurityError::UnauthorizedOrigin(origin.to_string()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenScope {
    Read,
    Write,
    Sync,
    Admin,
    Mcp,
    Relay,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScopedTokenRecord {
    pub token_id: String,
    pub label: String,
    pub token_hash: String,
    pub scopes: Vec<TokenScope>,
    pub revoked: bool,
}

/// Encrypted local credential vault (XChaCha20-Poly1305) keeping API keys out of plaintext SQLite rows.
/// Uses an OS-local keyfile (0600 on Unix) inside the SessionMesh data directory.
#[derive(Debug, Clone)]
pub struct CredentialVault {
    vault_path: PathBuf,
    key_path: PathBuf,
}

impl CredentialVault {
    pub fn open(data_dir: &Path) -> Result<Self, SecurityError> {
        let sec_dir = data_dir.join("secrets");
        fs::create_dir_all(&sec_dir).map_err(|e| SecurityError::VaultIo(e.to_string()))?;
        let key_path = sec_dir.join("vault.key");
        let vault_path = sec_dir.join("credentials.enc.json");

        if !key_path.exists() {
            let key = generate_key_256();
            fs::write(&key_path, hex::encode(key))
                .map_err(|e| SecurityError::VaultIo(e.to_string()))?;
            restrict_file_permissions(&key_path);
        }
        Ok(Self {
            vault_path,
            key_path,
        })
    }

    fn load_key(&self) -> Result<[u8; 32], SecurityError> {
        let raw = fs::read_to_string(&self.key_path)
            .map_err(|e| SecurityError::VaultIo(e.to_string()))?;
        let bytes = hex::decode(raw.trim()).map_err(|e| SecurityError::VaultIo(e.to_string()))?;
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| SecurityError::VaultIo("invalid vault key length".into()))?;
        Ok(arr)
    }

    fn load_map(&self) -> Result<BTreeMap<String, String>, SecurityError> {
        if !self.vault_path.exists() {
            return Ok(BTreeMap::new());
        }
        let key = self.load_key()?;
        let content = fs::read_to_string(&self.vault_path)
            .map_err(|e| SecurityError::VaultIo(e.to_string()))?;
        let env: EncryptedEnvelope =
            serde_json::from_str(&content).map_err(|e| SecurityError::VaultIo(e.to_string()))?;
        let plain = decrypt_xchacha20(&key, &env)?;
        serde_json::from_slice(&plain).map_err(|e| SecurityError::VaultIo(e.to_string()))
    }

    fn save_map(&self, map: &BTreeMap<String, String>) -> Result<(), SecurityError> {
        let key = self.load_key()?;
        let bytes = serde_json::to_vec(map).map_err(|e| SecurityError::VaultIo(e.to_string()))?;
        let env = encrypt_xchacha20(&key, &bytes)?;
        let json = serde_json::to_string_pretty(&env)
            .map_err(|e| SecurityError::VaultIo(e.to_string()))?;
        fs::write(&self.vault_path, json).map_err(|e| SecurityError::VaultIo(e.to_string()))?;
        restrict_file_permissions(&self.vault_path);
        Ok(())
    }

    pub fn set_secret(&self, name: &str, value: &str) -> Result<(), SecurityError> {
        let mut map = self.load_map()?;
        map.insert(name.to_string(), value.to_string());
        self.save_map(&map)
    }

    pub fn get_secret(&self, name: &str) -> Result<Option<String>, SecurityError> {
        let map = self.load_map()?;
        Ok(map.get(name).cloned())
    }

    pub fn delete_secret(&self, name: &str) -> Result<bool, SecurityError> {
        let mut map = self.load_map()?;
        let existed = map.remove(name).is_some();
        self.save_map(&map)?;
        Ok(existed)
    }

    pub fn list_secret_keys(&self) -> Result<Vec<String>, SecurityError> {
        let map = self.load_map()?;
        Ok(map.keys().cloned().collect())
    }

    pub fn rotate_vault_key(&self) -> Result<(), SecurityError> {
        let map = self.load_map()?;
        let new_key = generate_key_256();
        fs::write(&self.key_path, hex::encode(new_key))
            .map_err(|e| SecurityError::VaultIo(e.to_string()))?;
        restrict_file_permissions(&self.key_path);
        self.save_map(&map)
    }
}

#[cfg(unix)]
fn restrict_file_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_file_permissions(_path: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xchacha20_roundtrip_and_tamper_detection() {
        let key = generate_key_256();
        let msg = b"sessionmesh e2ee payload";
        let mut env = encrypt_xchacha20(&key, msg).unwrap();
        assert_eq!(decrypt_xchacha20(&key, &env).unwrap(), msg);

        env.ciphertext_b64.push('A');
        assert!(decrypt_xchacha20(&key, &env).is_err());
    }

    #[test]
    fn argon2id_derives_deterministic_key() {
        let salt = [7u8; 16];
        let k1 = derive_key_argon2id("correct horse battery staple", &salt).unwrap();
        let k2 = derive_key_argon2id("correct horse battery staple", &salt).unwrap();
        let k3 = derive_key_argon2id("wrong password", &salt).unwrap();
        assert_eq!(k1, k2);
        assert_ne!(k1, k3);
    }

    #[test]
    fn secret_redaction_strips_provider_keys() {
        let raw = "OpenAI sk-proj-abcdefghijklmnopqrstuvwxyz123456 Anthropic sk-ant-1234567890abcdef1234 Google AIzaSyD123456789012345678901234567";
        let redacted = redact_secrets(raw);
        assert!(!redacted.contains("sk-proj-"));
        assert!(!redacted.contains("sk-ant-"));
        assert!(!redacted.contains("AIzaSyD"));
        assert!(redacted.contains("[REDACTED:OPENAI_KEY]"));
        assert!(redacted.contains("[REDACTED:ANTHROPIC_KEY]"));
        assert!(redacted.contains("[REDACTED:GOOGLE_API_KEY]"));
    }

    #[test]
    fn path_traversal_is_blocked() {
        assert!(sanitize_filename("../../etc/passwd").is_err());
        assert!(sanitize_filename("dir/file.txt").is_err());
        assert!(sanitize_filename("..\\windows\\system32").is_err());
        assert_eq!(sanitize_filename("design-doc.md").unwrap(), "design-doc.md");
    }

    #[test]
    fn origin_validation_blocks_spoofed_websites() {
        let validator = OriginValidator::default_local(4180);
        assert!(validator.validate(Some("http://127.0.0.1:4180")).is_ok());
        assert!(validator
            .validate(Some("chrome-extension://abcdef"))
            .is_ok());
        assert!(validator
            .validate(Some("https://evil.example.com"))
            .is_err());
    }

    #[test]
    fn credential_vault_encrypts_and_rotates() {
        let tmp = tempfile::tempdir().unwrap();
        let vault = CredentialVault::open(tmp.path()).unwrap();
        vault.set_secret("openai_api_key", "sk-test-12345").unwrap();
        let raw_file = fs::read_to_string(tmp.path().join("secrets/credentials.enc.json")).unwrap();
        assert!(!raw_file.contains("sk-test-12345"));
        assert_eq!(
            vault.get_secret("openai_api_key").unwrap().as_deref(),
            Some("sk-test-12345")
        );
        vault.rotate_vault_key().unwrap();
        assert_eq!(
            vault.get_secret("openai_api_key").unwrap().as_deref(),
            Some("sk-test-12345")
        );
    }
}
