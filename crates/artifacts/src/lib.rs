use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use sessionmesh_protocol::compute_sha256_hex;
use sessionmesh_security::{sanitize_filename, SecurityError};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const DEFAULT_MAX_FILE_BYTES: u64 = 25 * 1024 * 1024; // 25 MiB per artifact
pub const DEFAULT_MAX_STORE_BYTES: u64 = 512 * 1024 * 1024; // 512 MiB default local quota

#[derive(Debug, Error)]
pub enum ArtifactError {
    #[error("security violation: {0}")]
    Security(#[from] SecurityError),
    #[error("artifact exceeds max size ({size} > {max} bytes)")]
    FileTooLarge { size: u64, max: u64 },
    #[error("storage quota exceeded ({current} + {incoming} > {quota} bytes)")]
    QuotaExceeded {
        current: u64,
        incoming: u64,
        quota: u64,
    },
    #[error("unsupported MIME type: {0}")]
    UnsupportedMimeType(String),
    #[error("artifact integrity check failed: expected {expected}, got {actual}")]
    IntegrityMismatch { expected: String, actual: String },
    #[error("artifact not found on disk: {0}")]
    NotFound(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
pub struct StoredArtifactBlob {
    pub sanitized_filename: String,
    pub content_hash: String,
    pub size_bytes: u64,
    pub compressed: bool,
    pub storage_rel_path: String,
    pub deduplicated: bool,
}

#[derive(Debug, Clone)]
pub struct ArtifactStore {
    root: PathBuf,
    max_file_bytes: u64,
    max_store_bytes: u64,
    compress_threshold: u64,
}

impl ArtifactStore {
    pub fn open(data_dir: &Path) -> Result<Self, ArtifactError> {
        let root = data_dir.join("artifacts");
        fs::create_dir_all(&root)?;
        Ok(Self {
            root,
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            max_store_bytes: DEFAULT_MAX_STORE_BYTES,
            compress_threshold: 4096,
        })
    }

    pub fn with_limits(mut self, max_file_bytes: u64, max_store_bytes: u64) -> Self {
        self.max_file_bytes = max_file_bytes;
        self.max_store_bytes = max_store_bytes;
        self
    }

    pub fn is_supported_mime(mime: &str) -> bool {
        let lower = mime.to_lowercase();
        lower.starts_with("text/")
            || lower.starts_with("image/")
            || lower.starts_with("audio/")
            || matches!(
                lower.as_str(),
                "application/pdf"
                    | "application/json"
                    | "application/xml"
                    | "application/yaml"
                    | "application/x-yaml"
                    | "application/toml"
                    | "application/javascript"
                    | "application/typescript"
                    | "application/octet-stream"
                    | "application/vnd.sessionmesh+json"
            )
    }

    pub fn put(
        &self,
        raw_filename: &str,
        mime_type: &str,
        bytes: &[u8],
    ) -> Result<StoredArtifactBlob, ArtifactError> {
        let sanitized_filename = sanitize_filename(raw_filename)?;
        if !Self::is_supported_mime(mime_type) {
            return Err(ArtifactError::UnsupportedMimeType(mime_type.to_string()));
        }
        let size_bytes = bytes.len() as u64;
        if size_bytes > self.max_file_bytes {
            return Err(ArtifactError::FileTooLarge {
                size: size_bytes,
                max: self.max_file_bytes,
            });
        }

        let content_hash = compute_sha256_hex(bytes);
        let should_compress = size_bytes >= self.compress_threshold
            && (mime_type.starts_with("text/") || mime_type == "application/json");
        let ext = if should_compress { "blob.gz" } else { "blob" };
        let rel = format!(
            "sha256/{}/{}/{}.{}",
            &content_hash[0..2],
            &content_hash[2..4],
            content_hash,
            ext
        );
        let full_path = self.root.join(&rel);

        if full_path.exists() {
            return Ok(StoredArtifactBlob {
                sanitized_filename,
                content_hash,
                size_bytes,
                compressed: should_compress,
                storage_rel_path: rel,
                deduplicated: true,
            });
        }

        let current_usage = self.total_disk_bytes()?;
        if current_usage + size_bytes > self.max_store_bytes {
            return Err(ArtifactError::QuotaExceeded {
                current: current_usage,
                incoming: size_bytes,
                quota: self.max_store_bytes,
            });
        }

        if let Some(parent) = full_path.parent() {
            fs::create_dir_all(parent)?;
        }

        if should_compress {
            let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(bytes)?;
            let compressed_bytes = encoder.finish()?;
            fs::write(&full_path, compressed_bytes)?;
        } else {
            fs::write(&full_path, bytes)?;
        }

        Ok(StoredArtifactBlob {
            sanitized_filename,
            content_hash,
            size_bytes,
            compressed: should_compress,
            storage_rel_path: rel,
            deduplicated: false,
        })
    }

    pub fn read_verified(
        &self,
        storage_rel_path: &str,
        expected_hash: &str,
        compressed: bool,
    ) -> Result<Vec<u8>, ArtifactError> {
        if storage_rel_path.contains("..") {
            return Err(ArtifactError::Security(SecurityError::InvalidPath(
                storage_rel_path.to_string(),
            )));
        }
        let full_path = self.root.join(storage_rel_path);
        if !full_path.exists() {
            return Err(ArtifactError::NotFound(storage_rel_path.to_string()));
        }
        let raw = fs::read(&full_path)?;
        let decoded = if compressed {
            let mut dec = GzDecoder::new(&raw[..]);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)?;
            out
        } else {
            raw
        };
        let actual_hash = compute_sha256_hex(&decoded);
        if actual_hash != expected_hash {
            return Err(ArtifactError::IntegrityMismatch {
                expected: expected_hash.to_string(),
                actual: actual_hash,
            });
        }
        Ok(decoded)
    }

    pub fn total_disk_bytes(&self) -> Result<u64, ArtifactError> {
        let mut total = 0u64;
        fn walk(dir: &Path, total: &mut u64) -> Result<(), std::io::Error> {
            if !dir.exists() {
                return Ok(());
            }
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let meta = entry.metadata()?;
                if meta.is_dir() {
                    walk(&entry.path(), total)?;
                } else {
                    *total += meta.len();
                }
            }
            Ok(())
        }
        walk(&self.root, &mut total)?;
        Ok(total)
    }

    /// Garbage collect unreferenced blobs on disk.
    pub fn garbage_collect(
        &self,
        referenced_rel_paths: &HashSet<String>,
    ) -> Result<usize, ArtifactError> {
        let mut removed = 0usize;
        fn walk(
            root: &Path,
            dir: &Path,
            keep: &HashSet<String>,
            removed: &mut usize,
        ) -> Result<(), std::io::Error> {
            if !dir.exists() {
                return Ok(());
            }
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_dir() {
                    walk(root, &path, keep, removed)?;
                } else if let Ok(rel) = path.strip_prefix(root) {
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    if !keep.contains(&rel_str) {
                        fs::remove_file(&path)?;
                        *removed += 1;
                    }
                }
            }
            Ok(())
        }
        walk(&self.root, &self.root, referenced_rel_paths, &mut removed)?;
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifact_store_deduplicates_and_verifies_integrity() {
        let tmp = tempfile::tempdir().unwrap();
        let store = ArtifactStore::open(tmp.path()).unwrap();
        let data = b"hello sessionmesh artifact content".repeat(200);
        let first = store.put("notes.md", "text/markdown", &data).unwrap();
        assert!(!first.deduplicated);
        assert!(first.compressed);

        let second = store.put("copy.md", "text/markdown", &data).unwrap();
        assert!(second.deduplicated);
        assert_eq!(first.content_hash, second.content_hash);

        let read_back = store
            .read_verified(
                &first.storage_rel_path,
                &first.content_hash,
                first.compressed,
            )
            .unwrap();
        assert_eq!(read_back, data);

        // Path traversal rejected
        assert!(store.put("../../evil.txt", "text/plain", b"x").is_err());
    }
}
