# MCP Server & Developer Ecosystem Integration

SessionMesh ships a built-in Model Context Protocol (MCP) JSON-RPC 2.0 server over stdio (`sessionmesh mcp serve`).

## Exposed Scoped Tools (10 Tools)
1. `list_sessions` — List active universal sessions.
2. `get_session_context` — Read non-excluded messages for a session.
3. `search_messages` — Search captured messages across sessions.
4. `compile_context` — Run the prompt-injection-hardened Context Compiler.
5. `list_memory` — Query shared memory (supports SQLite FTS5; never leaks `local_only` entries).
6. `add_memory` — Persist shared memory (requires explicit `authorized: true`).
7. `list_artifacts` — List session artifacts.
8. `read_artifact` — Read permitted artifact by UUID (no arbitrary filesystem access).
9. `list_providers` — Inspect provider capability matrix.
10. `create_branch` — Fork a non-destructive session branch.

## Configuration Examples

### VS Code / GitHub Copilot (`.vscode/mcp.json`)
```json
{
  "servers": {
    "sessionmesh": {
      "type": "stdio",
      "command": "sessionmesh",
      "args": ["mcp", "serve"]
    }
  }
}
```

### Claude Code / OpenCode / MCP-Compatible IDEs (`mcp.json`)
```json
{
  "mcpServers": {
    "sessionmesh": {
      "command": "sessionmesh",
      "args": ["mcp", "serve"]
    }
  }
}
```

### OpenAI Codex CLI (`~/.codex/config.toml`)
```toml
[mcp_servers.sessionmesh]
command = "sessionmesh"
args = ["mcp", "serve"]
```

### Gemini CLI (`~/.gemini/settings.json`)
```json
{
  "mcpServers": {
    "sessionmesh": {
      "command": "sessionmesh",
      "args": ["mcp", "serve"]
    }
  }
}
```
