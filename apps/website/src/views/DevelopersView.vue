<script setup lang="ts">
import { ref } from "vue";
import CopyButton from "@/components/ui/CopyButton.vue";
import { siteConfig } from "@/config/site";

type SdkTab = "typescript" | "python" | "rest";
const activeSdkTab = ref<SdkTab>("typescript");

const installCmd = `git clone ${siteConfig.urls.github}.git
cd Sessionmesh-Harness
cargo build --release -p sessionmesh-cli
./target/release/sessionmesh init
./target/release/sessionmesh config --show-token
./target/release/sessionmesh start`;

const mcpCopilotConfig = `{
  "servers": {
    "sessionmesh": {
      "type": "stdio",
      "command": "sessionmesh",
      "args": ["mcp", "serve"]
    }
  }
}`;

const mcpStandardConfig = `{
  "mcpServers": {
    "sessionmesh": {
      "command": "sessionmesh",
      "args": ["mcp", "serve"]
    }
  }
}`;

const sdkSnippets: Record<SdkTab, { label: string; code: string }> = {
  typescript: {
    label: "TypeScript SDK",
    code: `import { SessionMeshClient } from "@sessionmesh/sdk";

const client = new SessionMeshClient({
  baseUrl: "http://127.0.0.1:4180",
  token: process.env.SESSIONMESH_AUTH_TOKEN!,
});

const { session } = await client.createSession({
  title: "Multi-Provider Architecture Review",
  shared_instructions: "Cite concrete trade-offs.",
});

const compiled = await client.compileContext(session.session_id, {
  target_provider: "gemini-api",
  policy: "full",
  token_budget: 8192,
});`,
  },
  python: {
    label: "Python SDK",
    code: `from sessionmesh import SessionMeshClient

client = SessionMeshClient(
    token="sm_admin_...",
    base_url="http://127.0.0.1:4180",
)

created = client.create_session(
    title="Multi-Provider Architecture Review",
    shared_instructions="Cite concrete trade-offs.",
)
session_id = created["session"]["session_id"]
compiled = client.compile_context(session_id, target_provider="openai-api")`,
  },
  rest: {
    label: "REST / WebSocket API",
    code: `# Health check (unauthenticated)
curl http://127.0.0.1:4180/api/v1/health

# Create a universal session
curl -X POST http://127.0.0.1:4180/api/v1/sessions \\
  -H "Authorization: Bearer $SESSIONMESH_AUTH_TOKEN" \\
  -H "Content-Type: application/json" \\
  -d '{"title": "Cross-Provider Debug Session"}'

# Subscribe to live USP events with cursor replay
# ws://127.0.0.1:4180/api/v1/ws?token=<TOKEN>&session_id=<UUID>&after_seq_pk=0`,
  },
};

const repoTree = `Sessionmesh-Harness/
├── crates/               # Rust core workspace (protocol, security, storage, context, artifacts, adapters, core, api, mcp, relay, cli)
├── apps/
│   ├── dashboard/        # Local 15-view SvelteKit management dashboard
│   ├── browser-extension/# Manifest V3 WXT/Svelte extension (Chrome / Edge)
│   └── website/          # Public Vue 3 + TypeScript product website
├── adapters/             # Modular browser adapters (chatgpt, claude, gemini, copilot)
├── packages/             # @sessionmesh/protocol-types, provider-adapter-sdk, sdk
├── sdk/python/           # Zero-dependency Python client SDK
├── protocol/             # USP v1.0.0 specification, JSON Schemas, examples
├── migrations/           # Versioned SQLite WAL schema (24 tables + FTS5)
└── tests/                # Deterministic fixtures, Scenario A E2E, Playwright specs`;
</script>

<template>
  <div class="py-14 lg:py-20">
    <div class="editorial-container space-y-16">
      <header class="max-w-3xl space-y-4 border-b border-border pb-10">
        <div class="type-label">Developer Documentation</div>
        <h1 class="type-hero text-ink">Run locally. Integrate cleanly.</h1>
        <p class="type-body">
          Verified local build, runtime startup, API/SDK usage, MCP agent configuration, and
          monorepo layout directly matching the SessionMesh codebase.
        </p>
      </header>

      <!-- Prerequisites & Native Install -->
      <section class="grid grid-cols-1 gap-8 lg:grid-cols-12">
        <div class="space-y-3 lg:col-span-4">
          <div class="type-label">01 · Prerequisites &amp; Local Setup</div>
          <h2 class="type-subsection text-ink">Native Execution First</h2>
          <p class="type-body">
            Requires Rust 1.85+ (<code class="font-mono text-ink">cargo</code>) for the local
            runtime, plus Node.js 22+ and <code class="font-mono text-ink">pnpm</code> 10+ for the
            browser extension, dashboard, and TypeScript packages. Docker is optional.
          </p>
        </div>

        <div class="lg:col-span-8">
          <div class="rounded-preview border border-border bg-surface">
            <div class="flex items-center justify-between border-b border-border px-4 py-2.5">
              <span class="font-mono text-[11px] uppercase tracking-wider text-ink-muted">
                Build &amp; Initialize Local Runtime
              </span>
              <CopyButton :text="installCmd" label="Copy commands" />
            </div>
            <pre class="m-0 overflow-x-auto bg-base p-4 font-mono text-[12px] leading-relaxed text-ink-secondary">{{
              installCmd
            }}</pre>
          </div>
        </div>
      </section>

      <!-- SDK & API Examples -->
      <section class="grid grid-cols-1 gap-8 border-t border-border pt-12 lg:grid-cols-12">
        <div class="space-y-3 lg:col-span-4">
          <div class="type-label">02 · API &amp; SDKs</div>
          <h2 class="type-subsection text-ink">One Protocol Across Languages</h2>
          <p class="type-body">
            Every client authenticates against <code class="font-mono text-ink">127.0.0.1:4180/api/v1</code>
            using a scoped Bearer token and speaks identical USP v1.0.0 envelopes.
          </p>
        </div>

        <div class="lg:col-span-8">
          <div class="rounded-preview border border-border bg-surface">
            <div class="flex flex-wrap items-center justify-between gap-2 border-b border-border px-3 py-2.5">
              <div class="flex gap-1" role="tablist" aria-label="SDK language examples">
                <button
                  v-for="(item, key) in sdkSnippets"
                  :key="key"
                  type="button"
                  role="tab"
                  :aria-selected="activeSdkTab === key"
                  class="rounded-tech px-2.5 py-1 font-mono text-[11px] transition-colors"
                  :class="
                    activeSdkTab === key
                      ? 'bg-elevated text-ink'
                      : 'text-ink-muted hover:text-ink-secondary'
                  "
                  @click="activeSdkTab = key as SdkTab"
                >
                  {{ item.label }}
                </button>
              </div>
              <CopyButton :text="sdkSnippets[activeSdkTab].code" label="Copy snippet" />
            </div>
            <pre class="m-0 overflow-x-auto bg-base p-4 font-mono text-[12px] leading-relaxed text-ink-secondary">{{
              sdkSnippets[activeSdkTab].code
            }}</pre>
          </div>
        </div>
      </section>

      <!-- MCP Integrations -->
      <section class="grid grid-cols-1 gap-8 border-t border-border pt-12 lg:grid-cols-12">
        <div class="space-y-3 lg:col-span-4">
          <div class="type-label">03 · Model Context Protocol</div>
          <h2 class="type-subsection text-ink">Coding Agent Integration</h2>
          <p class="type-body">
            Run <code class="font-mono text-ink">sessionmesh mcp serve</code> over stdio to expose
            10 scoped tools (<code class="font-mono text-ink">list_sessions</code>,
            <code class="font-mono text-ink">compile_context</code>,
            <code class="font-mono text-ink">list_memory</code>,
            <code class="font-mono text-ink">create_branch</code>, etc.) without granting raw
            filesystem access.
          </p>
        </div>

        <div class="grid grid-cols-1 gap-4 md:grid-cols-2 lg:col-span-8">
          <div class="rounded-preview border border-border bg-surface">
            <div class="flex items-center justify-between border-b border-border px-4 py-2.5">
              <span class="font-mono text-[11px] text-ink-muted">VS Code / GitHub Copilot (.vscode/mcp.json)</span>
              <CopyButton :text="mcpCopilotConfig" label="Copy" />
            </div>
            <pre class="m-0 overflow-x-auto bg-base p-4 font-mono text-[12px] text-ink-secondary">{{
              mcpCopilotConfig
            }}</pre>
          </div>

          <div class="rounded-preview border border-border bg-surface">
            <div class="flex items-center justify-between border-b border-border px-4 py-2.5">
              <span class="font-mono text-[11px] text-ink-muted">Claude Code / Gemini CLI / OpenCode</span>
              <CopyButton :text="mcpStandardConfig" label="Copy" />
            </div>
            <pre class="m-0 overflow-x-auto bg-base p-4 font-mono text-[12px] text-ink-secondary">{{
              mcpStandardConfig
            }}</pre>
          </div>
        </div>
      </section>

      <!-- Repository Structure -->
      <section class="grid grid-cols-1 gap-8 border-t border-border pt-12 lg:grid-cols-12">
        <div class="space-y-3 lg:col-span-4">
          <div class="type-label">04 · Repository Structure</div>
          <h2 class="type-subsection text-ink">Modular Monorepo</h2>
          <p class="type-body">
            Contributors can author new provider adapters in
            <code class="font-mono text-ink">adapters/</code> using
            <code class="font-mono text-ink">@sessionmesh/provider-adapter-sdk</code> without
            modifying core Rust business logic.
          </p>
        </div>

        <div class="lg:col-span-8">
          <div class="rounded-preview border border-border bg-surface">
            <div class="border-b border-border px-4 py-2.5 font-mono text-[11px] uppercase tracking-wider text-ink-muted">
              Workspace Layout
            </div>
            <pre class="m-0 overflow-x-auto bg-base p-4 font-mono text-[12px] leading-relaxed text-ink-secondary">{{
              repoTree
            }}</pre>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>
