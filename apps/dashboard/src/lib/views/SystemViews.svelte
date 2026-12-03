<script lang="ts">
  import { apiFetch, store, type DashboardState } from "../store";
  import { Download, Upload, Copy, Trash2, ShieldAlert, CheckCircle2, RefreshCw } from "lucide-svelte";

  interface Props {
    state: DashboardState;
    refreshAll: () => Promise<void>;
  }
  let { state: s, refreshAll }: Props = $props();

  // Session Explorer
  let newTitle = $state("");
  let newInstructions = $state("");
  let searchQ = $state("");

  // Security redaction preview
  let redactInput = $state("Test key sk-proj-1234567890abcdefghijklmnop and AIzaSyD123456789012345678901234567");
  let redactOutput = $state("");
  let rotateMsg = $state("");

  // Settings
  let urlDraft = $state("http://127.0.0.1:4180");
  let tokenDraft = $state("");

  $effect(() => {
    urlDraft = s.runtimeUrl;
    tokenDraft = s.authToken;
  });

  async function createSession() {
    if (!newTitle.trim()) return;
    const res = await apiFetch<{ session: { session_id: string; active_branch_id: string } }>(
      s.runtimeUrl,
      s.authToken,
      "/sessions",
      {
        method: "POST",
        body: JSON.stringify({
          title: newTitle.trim(),
          shared_instructions: newInstructions.trim(),
        }),
      },
    );
    newTitle = "";
    newInstructions = "";
    store.update((st) => ({
      ...st,
      activeSessionId: res.session.session_id,
      activeBranchId: res.session.active_branch_id,
    }));
    await refreshAll();
  }

  async function cloneSession(id: string) {
    await apiFetch(s.runtimeUrl, s.authToken, `/sessions/${id}/clone`, { method: "POST" });
    await refreshAll();
  }

  async function deleteSession(id: string) {
    await apiFetch(s.runtimeUrl, s.authToken, `/sessions/${id}`, { method: "DELETE" });
    await refreshAll();
  }

  async function exportSession(id: string, title: string) {
    const archive = await apiFetch<Record<string, unknown>>(
      s.runtimeUrl,
      s.authToken,
      `/sessions/${id}/export`,
    );
    const blob = new Blob([JSON.stringify(archive, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${title.toLowerCase().replace(/[^a-z0-9]+/g, "-")}.sessionmesh`;
    a.click();
    URL.revokeObjectURL(url);
  }

  async function importArchive(e: Event) {
    const file = (e.target as HTMLInputElement).files?.[0];
    if (!file) return;
    const txt = await file.text();
    await apiFetch(s.runtimeUrl, s.authToken, "/sessions/import", {
      method: "POST",
      body: txt,
    });
    await refreshAll();
  }

  async function runRedactTest() {
    const res = await apiFetch<{ redacted: string }>(
      s.runtimeUrl,
      s.authToken,
      "/security/redact-preview",
      { method: "POST", body: JSON.stringify({ text: redactInput }) },
    );
    redactOutput = res.redacted;
  }

  async function rotateVaultKey() {
    await apiFetch(s.runtimeUrl, s.authToken, "/security/rotate-key", { method: "POST" });
    rotateMsg = "Local XChaCha20-Poly1305 vault key rotated and all secrets re-encrypted.";
    await refreshAll();
  }

  function saveConnectionSettings() {
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("sm_runtime_url", urlDraft);
      localStorage.setItem("sm_auth_token", tokenDraft);
    }
    store.update((st) => ({ ...st, runtimeUrl: urlDraft, authToken: tokenDraft }));
    refreshAll();
  }

  const mcpSnippet = JSON.stringify(
    {
      mcpServers: {
        sessionmesh: {
          command: "sessionmesh",
          args: ["mcp", "serve"],
        },
      },
    },
    null,
    2,
  );

  const vscodeCopilotMcpSnippet = JSON.stringify(
    {
      servers: {
        sessionmesh: {
          type: "stdio",
          command: "sessionmesh",
          args: ["mcp", "serve"],
        },
      },
    },
    null,
    2,
  );
</script>

{#if s.activePage === "overview"}
  <div class="space-y-4">
    <div class="grid grid-cols-2 gap-3 md:grid-cols-4">
      <div class="panel p-3.5">
        <div class="text-[11px] text-zinc-500">Active Sessions</div>
        <div class="mt-1 font-display text-2xl font-bold">{s.health?.active_sessions ?? 0}</div>
      </div>
      <div class="panel p-3.5">
        <div class="text-[11px] text-zinc-500">Captured Messages</div>
        <div class="mt-1 font-display text-2xl font-bold">{s.health?.total_messages ?? 0}</div>
      </div>
      <div class="panel p-3.5">
        <div class="text-[11px] text-zinc-500">Persisted USP Events</div>
        <div class="mt-1 font-display text-2xl font-bold">{s.health?.total_events ?? 0}</div>
      </div>
      <div class="panel p-3.5">
        <div class="text-[11px] text-zinc-500">SQLite WAL Integrity</div>
        <div class="mt-1 font-display text-lg font-bold {s.health?.db_integrity_ok ? 'text-emerald-400' : 'text-amber-400'}">
          {s.health ? (s.health.db_integrity_ok ? "Verified OK" : "Check Needed") : "Offline"}
        </div>
      </div>
    </div>

    <div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
      <div class="panel p-4 text-xs">
        <h3 class="mb-2 font-display text-sm font-semibold">Connected & Registered Providers</h3>
        <div class="space-y-1.5">
          {#each s.providers as p}
            <div class="flex items-center justify-between border-b border-zinc-800/50 py-1.5">
              <span>{p.display_name}</span>
              <span class="badge {p.configured ? 'bg-emerald-500/15 text-emerald-400' : 'bg-zinc-800 text-zinc-400'}">
                {p.configured ? "Ready" : "Needs Key"}
              </span>
            </div>
          {/each}
        </div>
      </div>

      <div class="panel p-4 text-xs">
        <h3 class="mb-2 font-display text-sm font-semibold">Recent Synchronization Activity</h3>
        {#if s.recentEvents.length === 0}
          <p class="text-zinc-500">No synchronization events recorded yet.</p>
        {:else}
          <div class="space-y-1.5">
            {#each s.recentEvents.slice(0, 8) as ev}
              <div class="flex items-center justify-between border-b border-zinc-800/50 py-1.5">
                <span class="font-mono text-violet-400">{ev.event.event_type}</span>
                <span class="text-zinc-400">{ev.event.provider_id} · {ev.latency_ms ?? 0}ms</span>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </div>
{:else if s.activePage === "sessions"}
  <div class="space-y-4">
    <div class="panel p-4 space-y-3 text-xs">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h2 class="font-display text-sm font-semibold">Universal Session Explorer</h2>
        <label class="btn cursor-pointer">
          <Upload class="h-3.5 w-3.5" /> Import .sessionmesh
          <input type="file" accept=".sessionmesh,.json" class="hidden" onchange={importArchive} />
        </label>
      </div>
      <div class="grid grid-cols-1 gap-2 md:grid-cols-3">
        <input class="input" placeholder="New session title" bind:value={newTitle} />
        <input class="input" placeholder="Shared user instructions (optional)" bind:value={newInstructions} />
        <button class="btn-primary" onclick={createSession}>Create Universal Session</button>
      </div>
      <input class="input" placeholder="Filter sessions by title or tag..." bind:value={searchQ} />
    </div>

    <div class="space-y-2">
      {#each s.sessions.filter((x) => !searchQ || x.title.toLowerCase().includes(searchQ.toLowerCase())) as sess}
        <div class="panel flex flex-wrap items-center justify-between gap-2 p-3.5 text-xs">
          <div>
            <div class="font-semibold">{sess.title}</div>
            <div class="font-mono text-[10px] text-zinc-500">
              {sess.session_id} · v{sess.version} · clock:{sess.logical_clock}
            </div>
          </div>
          <div class="flex items-center gap-1.5">
            <button
              class="btn"
              onclick={() => {
                store.update((st) => ({
                  ...st,
                  activeSessionId: sess.session_id,
                  activeBranchId: sess.active_branch_id,
                  activePage: "workspace",
                }));
                refreshAll();
              }}
            >Open</button>
            <button class="btn" onclick={() => cloneSession(sess.session_id)} title="Clone session">
              <Copy class="h-3.5 w-3.5" />
            </button>
            <button class="btn" onclick={() => exportSession(sess.session_id, sess.title)} title="Export .sessionmesh">
              <Download class="h-3.5 w-3.5" />
            </button>
            <button class="btn text-red-400" onclick={() => deleteSession(sess.session_id)} title="Delete session">
              <Trash2 class="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      {/each}
    </div>
  </div>
{:else if s.activePage === "devtools"}
  <div class="grid grid-cols-1 gap-4 lg:grid-cols-2 text-xs">
    <div class="panel p-4 space-y-2">
      <h2 class="font-display text-sm font-semibold">MCP Server Configuration (GitHub Copilot / Claude Code / Codex / Gemini CLI)</h2>
      <p class="text-zinc-500">
        Connect GitHub Copilot (VS Code `.vscode/mcp.json`) or any MCP-compatible coding agent to your local SessionMesh harness with scoped read/context/memory/branch tools.
      </p>
      <div class="text-[11px] font-semibold text-zinc-400">VS Code / GitHub Copilot (.vscode/mcp.json)</div>
      <pre class="rounded border border-zinc-800 bg-zinc-950 p-3 font-mono text-[11px]">{vscodeCopilotMcpSnippet}</pre>
      <div class="text-[11px] font-semibold text-zinc-400">Claude Code / Gemini CLI / OpenCode</div>
      <pre class="rounded border border-zinc-800 bg-zinc-950 p-3 font-mono text-[11px]">{mcpSnippet}</pre>
    </div>
    <div class="panel p-4 space-y-2">
      <h2 class="font-display text-sm font-semibold">REST / WebSocket / OpenAPI 3.1</h2>
      <p class="text-zinc-500">Versioned local API running at <code class="font-mono">{s.runtimeUrl}/api/v1</code></p>
      <div class="flex gap-2">
        <a class="btn" href="{s.runtimeUrl}/api/v1/openapi.json" target="_blank" rel="noreferrer">OpenAPI 3.1 Spec</a>
        <a class="btn" href="{s.runtimeUrl}/api/v1/health" target="_blank" rel="noreferrer">Health JSON</a>
      </div>
      <pre class="rounded border border-zinc-800 bg-zinc-950 p-3 font-mono text-[11px] overflow-auto">import &#123; SessionMeshClient &#125; from "@sessionmesh/sdk";
const sm = new SessionMeshClient(&#123; token: process.env.SESSIONMESH_AUTH_TOKEN! &#125;);
const sessions = await sm.listSessions();</pre>
    </div>
  </div>
{:else if s.activePage === "security"}
  <div class="space-y-4 text-xs">
    <div class="panel p-4 space-y-3">
      <div class="flex items-center justify-between">
        <h2 class="flex items-center gap-1.5 font-display text-sm font-semibold">
          <ShieldAlert class="h-4 w-4 text-violet-400" /> Secret Redaction & Key Rotation
        </h2>
        <button class="btn" onclick={rotateVaultKey}><RefreshCw class="h-3.5 w-3.5" /> Rotate Vault Key</button>
      </div>
      {#if rotateMsg}
        <p class="text-emerald-400">{rotateMsg}</p>
      {/if}
      <div class="flex gap-2">
        <input class="input" bind:value={redactInput} />
        <button class="btn-primary shrink-0" onclick={runRedactTest}>Test Redactor</button>
      </div>
      {#if redactOutput}
        <div class="rounded border border-zinc-800 bg-zinc-950 p-2.5 font-mono text-[11px] text-emerald-400">
          {redactOutput}
        </div>
      {/if}
    </div>

    <div class="panel p-4">
      <h3 class="mb-2 font-semibold">Structured Security Audit Log</h3>
      <div class="max-h-72 overflow-y-auto">
        <table class="w-full text-left">
          <thead class="border-b border-zinc-800 text-[11px] text-zinc-500">
            <tr>
              <th class="py-1">Time</th>
              <th class="py-1">Actor</th>
              <th class="py-1">Action</th>
              <th class="py-1">Outcome</th>
            </tr>
          </thead>
          <tbody>
            {#each s.auditLogs as log}
              <tr class="border-b border-zinc-800/50">
                <td class="py-1 font-mono text-[10px] text-zinc-500">{log.created_at}</td>
                <td class="py-1 font-mono">{log.actor}</td>
                <td class="py-1 font-mono">{log.action}</td>
                <td class="py-1">
                  <span class="badge {log.outcome === 'allowed' ? 'bg-emerald-500/15 text-emerald-400' : 'bg-red-500/20 text-red-400'}">
                    {log.outcome}
                  </span>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  </div>
{:else if s.activePage === "settings"}
  <div class="panel max-w-xl p-4 space-y-3 text-xs">
    <h2 class="font-display text-sm font-semibold">Local Runtime Connection & Preferences</h2>
    <div>
      <label class="mb-1 block text-zinc-500" for="set-url">Runtime URL</label>
      <input id="set-url" class="input" bind:value={urlDraft} />
    </div>
    <div>
      <label class="mb-1 block text-zinc-500" for="set-tok">Bearer Auth Token (`sessionmesh config --show-token`)</label>
      <input id="set-tok" type="password" class="input" bind:value={tokenDraft} />
    </div>
    <button class="btn-primary" onclick={saveConnectionSettings}>Save & Reconnect</button>
  </div>
{:else if s.activePage === "onboarding"}
  <div class="panel max-w-2xl p-5 space-y-3 text-xs">
    <h2 class="font-display text-base font-semibold">Local-First Onboarding Checklist</h2>
    <p class="text-zinc-500">No cloud account required. Everything runs locally on 127.0.0.1 with SQLite WAL.</p>
    <ul class="space-y-2">
      <li class="flex items-center gap-2">
        <CheckCircle2 class="h-4 w-4 {s.connected ? 'text-emerald-400' : 'text-zinc-600'}" />
        <span>1. Start local runtime: <code class="font-mono">sessionmesh init && sessionmesh start</code></span>
      </li>
      <li class="flex items-center gap-2">
        <CheckCircle2 class="h-4 w-4 {s.authToken ? 'text-emerald-400' : 'text-zinc-600'}" />
        <span>2. Paste your local token from <code class="font-mono">sessionmesh config --show-token</code> into Settings.</span>
      </li>
      <li class="flex items-center gap-2">
        <CheckCircle2 class="h-4 w-4 {s.sessions.length > 0 ? 'text-emerald-400' : 'text-zinc-600'}" />
        <span>3. Create your first Universal Session in Session Explorer.</span>
      </li>
      <li class="flex items-center gap-2">
        <CheckCircle2 class="h-4 w-4 text-zinc-500" />
        <span>4. Load the built browser extension from <code class="font-mono">apps/browser-extension/.output/chrome-mv3</code> to sync ChatGPT, Claude, and Gemini tabs.</span>
      </li>
    </ul>
  </div>
{:else if s.activePage === "docs"}
  <div class="panel max-w-3xl p-5 space-y-3 text-xs leading-relaxed">
    <h2 class="font-display text-base font-semibold">SessionMesh & USP v1.0.0 Architecture</h2>
    <p>
      <strong>Philosophy:</strong> AI sessions belong to users, not AI providers. SessionMesh stores an append-only event log in SQLite WAL and compiles portable, prompt-injection-hardened context packages for any connected provider.
    </p>
    <h3 class="font-semibold text-zinc-200">Explicit Synchronization Boundaries</h3>
    <ul class="list-disc pl-5 space-y-1 text-zinc-400">
      <li><strong>Shared Session Sync:</strong> Real-time USP v1.0.0 event distribution across dashboard, extension sidebars, CLI, MCP, and optional E2EE relay.</li>
      <li><strong>Visible Transcript Capture:</strong> Authorized DOM observation of rendered messages on ChatGPT, Claude, and Gemini without private endpoints or cookie access.</li>
      <li><strong>Model Context Sync:</strong> Context Compiler formats user instructions, shared memory, and historical transcripts for explicit user-authorized handoff.</li>
      <li><strong>Native Provider Sync:</strong> Only performed when an official provider API explicitly supports it. Browser overlays never impersonate native provider messages.</li>
    </ul>
  </div>
{/if}
