# Security Policy

## Supported Versions
SessionMesh `0.1.x` receives active security patches on `main`.

## Reporting a Vulnerability
Please report suspected security vulnerabilities privately via GitHub Security Advisories rather than public issues. Include reproduction steps, affected crate/package, and potential impact.

## Security Guarantees & Scope
- Local runtime binds to `127.0.0.1` by default and requires a 256-bit Bearer token + strict Origin allowlist.
- Provider API keys are encrypted locally using XChaCha20-Poly1305 and excluded from SQLite rows, logs, and `.sessionmesh` archives.
- See [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md) for the complete threat matrix and explicit non-claims.
