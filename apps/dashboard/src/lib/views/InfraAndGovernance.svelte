<script lang="ts">
  import { apiFetch, store, type DashboardState } from "../store";
  import { KeyRound, Plus, Trash2, Search, Upload, GitBranch, Bookmark, Pause, Play } from "lucide-svelte";

  interface Props {
    state: DashboardState;
    refreshAll: () => Promise<void>;
  }
  let { state: s, refreshAll }: Props = $props();

  // Provider credential form
  let credProvider = $state("openai-api");
  let credSecret = $state("");
  let credBaseUrl = $state("");
  let credStatus = $state("");

  // Memory form
  let memTitle = $state("");
  let memContent = $state("");
  let memScope = $state("project");
  let memCategory = $state("decision");
  let memPrivacy = $state("shared");
  let memSearch = $state("");

  // Artifact upload
  let artStatus = $state("");

  // Branch & Checkpoint forms
  let branchName = $state("");
  let forkMsgId = $state("");
  let checkpointLabel = $state("");

  async function saveCredential() {
    try {
      await apiFetch(s.runtimeUrl, s.authToken, `/providers/${credProvider}/credentials`, {
        method: "POST",
        body: JSON.stringify({
          secret_value: credSecret,
          base_url: credBaseUrl || undefined,
        }),
      });
      credSecret = "";
      credStatus = `Encrypted credential stored in vault for ${credProvider}.`;
      await refreshAll();
    } catch (err) {
      credStatus = String(err);
    }
  }

  async function addMemory() {
    if (!memTitle.trim() || !memContent.trim()) return;
    await apiFetch(s.runtimeUrl, s.authToken, "/memory", {
      method: "POST",
      body: JSON.stringify({
        session_id: memScope === "session" ? s.activeSessionId : null,
        scope: memScope,
        category: memCategory,
        title: memTitle.trim(),
        content: memContent.trim(),
        privacy_level: memPrivacy,
      }),
    });
    memTitle = "";
    memContent = "";
    await refreshAll();
  }

  async function runMemorySearch() {
    if (!memSearch.trim()) {
      await refreshAll();
      return;
    }
    const res = await apiFetch<{ memory: DashboardState["memory"] }>(
      s.runtimeUrl,
      s.authToken,
      `/memory/search?q=${encodeURIComponent(memSearch.trim())}`,
    );
    store.update((st) => ({ ...st, memory: res.memory }));
  }

  async function deleteMemory(id: string) {
    await apiFetch(s.runtimeUrl, s.authToken, `/memory/${id}`, { method: "DELETE" });
    await refreshAll();
  }

  async function handleFileUpload(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    const buf = await file.arrayBuffer();
    const bytes = new Uint8Array(buf);
    let binary = "";
    for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
    const b64 = btoa(binary);
    await apiFetch(s.runtimeUrl, s.authToken, "/artifacts", {
      method: "POST",
      body: JSON.stringify({
        session_id: s.activeSessionId,
        filename: file.name,
        mime_type: file.type || "text/plain",
        source_provider: "dashboard",
        content_base64: b64,
      }),
    });
    artStatus = `Stored ${file.name} in SHA-256 content-addressable store.`;
    input.value = "";
    await refreshAll();
  }

  async function createBranch() {
    if (!s.activeSessionId || !branchName.trim()) return;
    await apiFetch(s.runtimeUrl, s.authToken, `/sessions/${s.activeSessionId}/branches`, {
      method: "POST",
      body: JSON.stringify({
        name: branchName.trim(),
        parent_branch_id: s.activeBranchId,
        fork_message_id: forkMsgId || undefined,
      }),
    });
    branchName = "";
    await refreshAll();
  }

  async function createCheckpoint() {
    if (!s.activeSessionId || !checkpointLabel.trim()) return;
    await apiFetch(s.runtimeUrl, s.authToken, `/sessions/${s.activeSessionId}/checkpoints`, {
      method: "POST",
      body: JSON.stringify({
        label: checkpointLabel.trim(),
        branch_id: s.activeBranchId,
      }),
    });
    checkpointLabel = "";
    await refreshAll();
  }

  async function restoreCheckpoint(cpId: string) {
    await apiFetch(s.runtimeUrl, s.authToken, `/checkpoints/${cpId}/restore`, { method: "POST" });
    await refreshAll();
  }

  async function toggleGlobalPause() {
    const paused = !s.health?.sync_globally_paused;
    await apiFetch(s.runtimeUrl, s.authToken, "/sync/pause", {
      method: "POST",
      body: JSON.stringify({ paused }),
    });
    await refreshAll();
  }
</script>

{#if s.activePage === "providers"}
  <div class="space-y-4">
    <div class="panel p-4">
      <h2 class="font-display text-sm font-semibold">Provider Capability Matrix</h2>
      <p class="mb-3 text-xs text-zinc-500">
        Explicitly negotiated capabilities. Browser adapters never auto-submit or mutate native provider history.
      </p>
      <div class="overflow-x-auto">
        <table class="w-full text-left text-xs">
          <thead class="border-b border-zinc-800 text-[11px] text-zinc-500">
            <tr>
              <th class="py-2">Provider</th>
              <th class="py-2">Kind</th>
              <th class="py-2">Status</th>
              <th class="py-2">Capture</th>
              <th class="py-2">Stream</th>
              <th class="py-2">Ctx Prep</th>
              <th class="py-2">API Submit</th>
              <th class="py-2">Native Mutate</th>
              <th class="py-2">Offline</th>
            </tr>
          </thead>
          <tbody>
            {#each s.providers as p}
              <tr class="border-b border-zinc-800/60">
                <td class="py-2">
                  <div class="font-medium">{p.display_name}</div>
                  <div class="font-mono text-[10px] text-zinc-500">{p.provider_id}</div>
                </td>
                <td class="py-2"><span class="badge bg-zinc-800 text-zinc-300">{p.kind}</span></td>
                <td class="py-2">
                  <span class="badge {p.configured ? 'bg-emerald-500/20 text-emerald-400' : 'bg-amber-500/20 text-amber-400'}">
                    {p.configured ? "Ready" : "Key Needed"}
                  </span>
                </td>
                <td class="py-2">{p.capabilities.transcript_capture ? "Yes" : "—"}</td>
                <td class="py-2">{p.capabilities.streaming_capture ? "Yes" : "—"}</td>
                <td class="py-2">{p.capabilities.context_preparation ? "Yes" : "—"}</td>
                <td class="py-2">{p.capabilities.context_submission ? "Yes" : "Unavailable"}</td>
                <td class="py-2">{p.capabilities.native_history_mutation ? "Yes" : "Unavailable"}</td>
                <td class="py-2">{p.capabilities.offline_support ? "Yes" : "—"}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>

    <div class="panel p-4">
      <h3 class="mb-2 flex items-center gap-1.5 text-xs font-semibold">
        <KeyRound class="h-3.5 w-3.5 text-violet-400" />
        Configure Encrypted API Credentials (XChaCha20-Poly1305 Local Vault)
      </h3>
      <div class="grid grid-cols-1 gap-2 md:grid-cols-4">
        <select class="input" bind:value={credProvider}>
          <option value="openai-api">openai-api</option>
          <option value="anthropic-api">anthropic-api</option>
          <option value="gemini-api">gemini-api</option>
          <option value="github-models-api">github-models-api (GitHub Copilot / Models PAT)</option>
          <option value="openai-compatible">openai-compatible</option>
        </select>
        <input class="input" type="password" placeholder="API Key (stored encrypted, never in SQLite)" bind:value={credSecret} />
        <input class="input" placeholder="Custom Base URL (optional)" bind:value={credBaseUrl} />
        <button class="btn-primary" onclick={saveCredential}>Save to Vault</button>
      </div>
      {#if credStatus}
        <p class="mt-2 text-xs text-emerald-400">{credStatus}</p>
      {/if}
    </div>
  </div>
{:else if s.activePage === "memory"}
  <div class="space-y-4">
    <div class="panel p-4 space-y-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h2 class="font-display text-sm font-semibold">Shared Memory Engine (SQLite FTS5)</h2>
        <div class="flex gap-2">
          <input class="input w-56" placeholder="Full-text search memory..." bind:value={memSearch} />
          <button class="btn" onclick={runMemorySearch}><Search class="h-3.5 w-3.5" /> Search</button>
        </div>
      </div>

      <div class="grid grid-cols-1 gap-2 md:grid-cols-5">
        <input class="input" placeholder="Memory title" bind:value={memTitle} />
        <input class="input md:col-span-2" placeholder="Requirement, decision, or constraint..." bind:value={memContent} />
        <select class="input" bind:value={memScope}>
          <option value="session">session</option>
          <option value="project">project</option>
          <option value="user">user</option>
          <option value="working">working</option>
        </select>
        <div class="flex gap-1.5">
          <select class="input" bind:value={memPrivacy}>
            <option value="shared">shared</option>
            <option value="local_only">local_only</option>
          </select>
          <button class="btn-primary shrink-0" onclick={addMemory}><Plus class="h-3.5 w-3.5" /> Add</button>
        </div>
      </div>
    </div>

    <div class="grid grid-cols-1 gap-2 md:grid-cols-2">
      {#each s.memory as m (m.memory_id)}
        <div class="panel p-3 text-xs">
          <div class="mb-1 flex items-center justify-between">
            <div class="flex items-center gap-1.5">
              <strong>{m.title}</strong>
              <span class="badge bg-zinc-800">{m.scope}</span>
              <span class="badge bg-cyan-500/15 text-cyan-400">{m.privacy_level}</span>
            </div>
            <button class="btn py-0.5 px-1.5 text-red-400" onclick={() => deleteMemory(m.memory_id)} aria-label="Delete memory">
              <Trash2 class="h-3 w-3" />
            </button>
          </div>
          <p class="text-zinc-300">{m.content}</p>
        </div>
      {/each}
    </div>
  </div>
{:else if s.activePage === "artifacts"}
  <div class="space-y-4">
    <div class="panel flex flex-wrap items-center justify-between gap-3 p-4">
      <div>
        <h2 class="font-display text-sm font-semibold">Content-Addressable Artifact Explorer</h2>
        <p class="text-xs text-zinc-500">
          SHA-256 deduplicated local storage · Current disk usage: {(s.artifactDiskBytes / 1024).toFixed(1)} KiB
        </p>
      </div>
      <label class="btn-primary cursor-pointer">
        <Upload class="h-3.5 w-3.5" /> Upload Artifact
        <input type="file" class="hidden" onchange={handleFileUpload} />
      </label>
    </div>
    {#if artStatus}
      <p class="text-xs text-emerald-400">{artStatus}</p>
    {/if}
    <div class="panel overflow-x-auto p-4 text-xs">
      <table class="w-full text-left">
        <thead class="border-b border-zinc-800 text-[11px] text-zinc-500">
          <tr>
            <th class="py-1.5">Filename</th>
            <th class="py-1.5">MIME</th>
            <th class="py-1.5">Size</th>
            <th class="py-1.5">SHA-256</th>
            <th class="py-1.5">Compressed</th>
          </tr>
        </thead>
        <tbody>
          {#each s.artifacts as a}
            <tr class="border-b border-zinc-800/50">
              <td class="py-2 font-medium">{a.filename}</td>
              <td class="py-2 font-mono text-[11px]">{a.mime_type}</td>
              <td class="py-2">{a.size_bytes} B</td>
              <td class="py-2 font-mono text-[11px] text-zinc-400">{a.content_hash.slice(0, 16)}...</td>
              <td class="py-2">{a.compressed ? "gzip" : "raw"}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
{:else if s.activePage === "branches"}
  <div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
    <div class="panel p-4 space-y-3 text-xs">
      <h2 class="flex items-center gap-1.5 font-display text-sm font-semibold">
        <GitBranch class="h-4 w-4 text-violet-400" /> Session Branches (Non-Destructive DAG)
      </h2>
      <div class="flex gap-2">
        <input class="input" placeholder="New branch name (e.g., gemini-review)" bind:value={branchName} />
        <select class="input" bind:value={forkMsgId}>
          <option value="">Fork at branch head</option>
          {#each s.messages as m}
            <option value={m.message_id}>clk:{m.logical_clock} ({m.provider_id})</option>
          {/each}
        </select>
        <button class="btn-primary shrink-0" onclick={createBranch} disabled={!s.activeSessionId}>Fork</button>
      </div>
      <div class="space-y-1.5">
        {#each s.branches as b}
          <div class="flex items-center justify-between rounded border border-zinc-800 p-2.5">
            <div>
              <strong class="font-mono">{b.name}</strong>
              <span class="ml-2 font-mono text-[10px] text-zinc-500">{b.branch_id.slice(0, 8)}</span>
            </div>
            <button
              class="btn py-0.5 text-[11px]"
              onclick={() => {
                store.update((st) => ({ ...st, activeBranchId: b.branch_id }));
                refreshAll();
              }}
            >
              {b.branch_id === s.activeBranchId ? "Active" : "Switch"}
            </button>
          </div>
        {/each}
      </div>
    </div>

    <div class="panel p-4 space-y-3 text-xs">
      <h2 class="flex items-center gap-1.5 font-display text-sm font-semibold">
        <Bookmark class="h-4 w-4 text-cyan-400" /> SessionMesh Checkpoints
      </h2>
      <p class="text-[11px] text-zinc-500">
        Restoring a checkpoint creates a new local branch at that revision (never claims native external provider rollback).
      </p>
      <div class="flex gap-2">
        <input class="input" placeholder="Checkpoint label (e.g., v1-architecture)" bind:value={checkpointLabel} />
        <button class="btn-primary shrink-0" onclick={createCheckpoint} disabled={!s.activeSessionId}>Snapshot</button>
      </div>
      <div class="space-y-1.5">
        {#each s.checkpoints as cp}
          <div class="flex items-center justify-between rounded border border-zinc-800 p-2.5">
            <div>
              <strong>{cp.label}</strong>
              <div class="font-mono text-[10px] text-zinc-500">seq:{cp.event_seq_pk} · clk:{cp.logical_clock}</div>
            </div>
            <button class="btn py-0.5 text-[11px]" onclick={() => restoreCheckpoint(cp.checkpoint_id)}>
              Restore as Branch
            </button>
          </div>
        {/each}
      </div>
    </div>
  </div>
{:else if s.activePage === "sync"}
  <div class="space-y-4">
    <div class="panel flex items-center justify-between p-4">
      <div>
        <h2 class="font-display text-sm font-semibold">Synchronization Monitor</h2>
        <p class="text-xs text-zinc-500">
          Real persisted USP events, acknowledgments, and measured local persistence latency.
        </p>
      </div>
      <button class="btn" onclick={toggleGlobalPause}>
        {#if s.health?.sync_globally_paused}
          <Play class="h-3.5 w-3.5 text-emerald-400" /> Resume Global Sync
        {:else}
          <Pause class="h-3.5 w-3.5 text-amber-400" /> Pause Global Sync
        {/if}
      </button>
    </div>

    <div class="panel overflow-x-auto p-4 text-xs">
      <table class="w-full text-left">
        <thead class="border-b border-zinc-800 text-[11px] text-zinc-500">
          <tr>
            <th class="py-1.5">Seq</th>
            <th class="py-1.5">Event Type</th>
            <th class="py-1.5">Provider</th>
            <th class="py-1.5">Origin</th>
            <th class="py-1.5">Clock</th>
            <th class="py-1.5">Status</th>
            <th class="py-1.5">Latency</th>
          </tr>
        </thead>
        <tbody>
          {#each s.recentEvents as row}
            <tr class="border-b border-zinc-800/50">
              <td class="py-1.5 font-mono">#{row.seq_pk}</td>
              <td class="py-1.5 font-mono text-violet-400">{row.event.event_type}</td>
              <td class="py-1.5">{row.event.provider_id}</td>
              <td class="py-1.5 font-mono text-[11px] text-zinc-400">{row.event.origin_id}</td>
              <td class="py-1.5 font-mono">{row.event.logical_clock}</td>
              <td class="py-1.5"><span class="badge bg-emerald-500/15 text-emerald-400">{row.delivery_status}</span></td>
              <td class="py-1.5 font-mono">{row.latency_ms ?? 0} ms</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
{/if}
