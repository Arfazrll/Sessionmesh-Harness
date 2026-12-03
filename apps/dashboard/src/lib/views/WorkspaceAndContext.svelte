<script lang="ts">
  import { apiFetch, store, type DashboardState } from "../store";
  import type { CompiledContext, ContextPolicy } from "@sessionmesh/protocol-types";
  import { Send, GitCompare, EyeOff, Eye, RefreshCw, ArrowRightLeft } from "lucide-svelte";

  interface Props {
    state: DashboardState;
    refreshAll: () => Promise<void>;
  }
  let { state: s, refreshAll }: Props = $props();

  // Workspace controls
  let selectedProvider = $state("fixture-alpha");
  let selectedModel = $state("");
  let promptInput = $state("");
  let sending = $state(false);
  let compareMode = $state(false);
  let compareSecondProvider = $state("fixture-beta");
  let compareResults = $state<Array<{ provider_id: string; ok: boolean; text?: string; error?: string }>>([]);

  // Context Inspector controls
  let targetProvider = $state("gemini-web");
  let policy = $state<ContextPolicy>("full");
  let tokenBudget = $state(8192);
  let relevanceQuery = $state("");
  let compiling = $state(false);
  let handoffMsg = $state("");

  // Timeline filter
  let providerFilter = $state("");

  const apiProviders = $derived(s.providers.filter((p) => p.kind !== "browser"));

  async function sendWorkspacePrompt() {
    if (!s.activeSessionId || !promptInput.trim() || sending) return;
    sending = true;
    compareResults = [];
    store.update((st) => ({ ...st, streamingText: "", error: null }));
    try {
      if (compareMode) {
        const res = await apiFetch<{ results: Array<Record<string, unknown>> }>(
          s.runtimeUrl,
          s.authToken,
          `/sessions/${s.activeSessionId}/workspace/compare`,
          {
            method: "POST",
            body: JSON.stringify({
              branch_id: s.activeBranchId,
              prompt: promptInput.trim(),
              targets: [
                { provider_id: selectedProvider, model: selectedModel || undefined },
                { provider_id: compareSecondProvider },
              ],
            }),
          },
        );
        compareResults = res.results.map((r) => ({
          provider_id: String(r.provider_id),
          ok: Boolean(r.ok),
          text: (r.assistant_message as { plain_text?: string } | undefined)?.plain_text,
          error: r.error ? String(r.error) : undefined,
        }));
      } else {
        await apiFetch(
          s.runtimeUrl,
          s.authToken,
          `/sessions/${s.activeSessionId}/workspace/send`,
          {
            method: "POST",
            body: JSON.stringify({
              provider_id: selectedProvider,
              model: selectedModel || undefined,
              branch_id: s.activeBranchId,
              prompt: promptInput.trim(),
            }),
          },
        );
      }
      promptInput = "";
      await refreshAll();
    } catch (err) {
      store.update((st) => ({
        ...st,
        error: err instanceof Error ? err.message : String(err),
      }));
    } finally {
      sending = false;
      store.update((st) => ({ ...st, streamingText: "" }));
    }
  }

  async function toggleMessagePrivacy(messageId: string, currentExcluded: boolean) {
    try {
      await apiFetch(s.runtimeUrl, s.authToken, `/messages/${messageId}/privacy`, {
        method: "PATCH",
        body: JSON.stringify({ excluded_from_sync: !currentExcluded }),
      });
      await refreshAll();
    } catch (err) {
      store.update((st) => ({ ...st, error: String(err) }));
    }
  }

  async function runCompile() {
    if (!s.activeSessionId) return;
    compiling = true;
    handoffMsg = "";
    try {
      const compiled = await apiFetch<CompiledContext>(
        s.runtimeUrl,
        s.authToken,
        `/sessions/${s.activeSessionId}/context/compile`,
        {
          method: "POST",
          body: JSON.stringify({
            branch_id: s.activeBranchId,
            target_provider: targetProvider,
            policy,
            token_budget: Number(tokenBudget),
            relevance_query: relevanceQuery || undefined,
          }),
        },
      );
      store.update((st) => ({ ...st, compiledContext: compiled }));
      await refreshAll();
    } catch (err) {
      store.update((st) => ({ ...st, error: String(err) }));
    } finally {
      compiling = false;
    }
  }

  async function authorizeHandoff() {
    if (!s.activeSessionId || !s.compiledContext) return;
    try {
      await apiFetch(
        s.runtimeUrl,
        s.authToken,
        `/sessions/${s.activeSessionId}/context/handoff`,
        {
          method: "POST",
          body: JSON.stringify({
            snapshot_id: s.compiledContext.snapshot_id,
            source_provider: "sessionmesh",
            destination_provider: s.compiledContext.target_provider,
            mode: "assisted",
            authorized_by_user: true,
          }),
        },
      );
      if (typeof navigator !== "undefined" && navigator.clipboard) {
        await navigator.clipboard.writeText(s.compiledContext.formatted_prompt).catch(() => {});
      }
      handoffMsg = `Authorized handoff to ${s.compiledContext.target_provider} & copied compiled context.`;
      await refreshAll();
    } catch (err) {
      store.update((st) => ({ ...st, error: String(err) }));
    }
  }

  const filteredMessages = $derived(
    providerFilter ? s.messages.filter((m) => m.provider_id === providerFilter) : s.messages,
  );
  const estTotalTokens = $derived(
    s.messages.reduce((sum, m) => sum + Math.ceil((m.plain_text?.length ?? 0) / 4), 0),
  );
</script>

{#if s.activePage === "workspace"}
  <div class="flex h-full flex-col gap-3">
    <div class="panel flex flex-wrap items-center justify-between gap-2 p-3">
      <div class="flex flex-wrap items-center gap-2">
        <label class="text-xs text-zinc-500" for="ws-prov">Provider</label>
        <select id="ws-prov" class="input w-48" bind:value={selectedProvider}>
          {#each apiProviders as p}
            <option value={p.provider_id}>
              {p.display_name} {p.configured ? "" : "(needs key)"}
            </option>
          {/each}
        </select>

        <input
          class="input w-40"
          placeholder="Model (optional)"
          bind:value={selectedModel}
        />

        <label class="inline-flex items-center gap-1.5 text-xs text-zinc-400 cursor-pointer">
          <input type="checkbox" bind:checked={compareMode} />
          <GitCompare class="h-3.5 w-3.5" />
          Parallel Compare
        </label>

        {#if compareMode}
          <select class="input w-44" bind:value={compareSecondProvider}>
            {#each apiProviders as p}
              <option value={p.provider_id}>{p.display_name}</option>
            {/each}
          </select>
        {/if}
      </div>

      <div class="flex items-center gap-3 text-xs text-zinc-500">
        <span>Est. Session Context: <strong class="text-zinc-200">{estTotalTokens}</strong> tok</span>
        <button class="btn" onclick={() => store.update((st) => ({ ...st, activePage: "context" }))}>
          <ArrowRightLeft class="h-3.5 w-3.5" />
          Handoff Inspector
        </button>
      </div>
    </div>

    <div class="panel flex-1 space-y-2.5 overflow-y-auto p-4">
      {#if !s.activeSessionId}
        <p class="text-xs text-zinc-500">Create or select a universal session from the top bar to start.</p>
      {:else if s.messages.length === 0}
        <p class="text-xs text-zinc-500">
          No messages yet. Send a prompt to any configured official API, local Ollama, or simulated fixture provider. Switch providers mid-session to test live context handoff.
        </p>
      {:else}
        {#each s.messages as msg (msg.message_id)}
          <article
            class="rounded-md border p-3 text-xs {msg.role === 'user'
              ? 'border-violet-500/30 bg-violet-500/5'
              : 'border-zinc-200 bg-zinc-50 dark:border-zinc-800 dark:bg-zinc-950/70'}"
          >
            <div class="mb-1.5 flex items-center justify-between gap-2 text-[11px] text-zinc-500">
              <div class="flex items-center gap-2">
                <span class="badge bg-zinc-200 text-zinc-800 dark:bg-zinc-800 dark:text-zinc-200">
                  {msg.role}
                </span>
                <span class="badge bg-cyan-500/15 text-cyan-600 dark:text-cyan-400">
                  {msg.provider_id}{msg.model_id ? `/${msg.model_id}` : ""}
                </span>
                <span class="font-mono">clk:{msg.logical_clock}</span>
                {#if msg.excluded_from_sync}
                  <span class="badge bg-amber-500/20 text-amber-400">excluded from sync</span>
                {/if}
              </div>
              <button
                class="btn py-0.5 px-1.5 text-[10px]"
                onclick={() => toggleMessagePrivacy(msg.message_id, msg.excluded_from_sync)}
                title="Toggle cross-provider sharing exclusion"
              >
                {#if msg.excluded_from_sync}
                  <Eye class="h-3 w-3" /> Include
                {:else}
                  <EyeOff class="h-3 w-3" /> Exclude
                {/if}
              </button>
            </div>
            <pre class="whitespace-pre-wrap font-sans leading-relaxed text-zinc-800 dark:text-zinc-200">{msg.plain_text}</pre>
          </article>
        {/each}
      {/if}

      {#if s.streamingText}
        <div class="rounded-md border border-cyan-500/40 bg-cyan-500/5 p-3 text-xs">
          <div class="mb-1 font-mono text-[10px] text-cyan-400">STREAMING DELTA...</div>
          <pre class="whitespace-pre-wrap font-sans">{s.streamingText}</pre>
        </div>
      {/if}

      {#if compareResults.length > 0}
        <div class="grid grid-cols-1 gap-3 pt-2 md:grid-cols-2">
          {#each compareResults as r}
            <div class="rounded-md border border-zinc-700 p-3 text-xs">
              <div class="mb-1 flex items-center justify-between">
                <strong>{r.provider_id}</strong>
                <span class="badge {r.ok ? 'bg-emerald-500/20 text-emerald-400' : 'bg-red-500/20 text-red-400'}">
                  {r.ok ? "ok" : "error"}
                </span>
              </div>
              <p class="whitespace-pre-wrap text-zinc-300">{r.ok ? r.text : r.error}</p>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <form
      class="panel flex items-end gap-2 p-3"
      onsubmit={(e) => {
        e.preventDefault();
        sendWorkspacePrompt();
      }}
    >
      <textarea
        class="input min-h-[60px] flex-1 resize-y"
        placeholder="Write your prompt (compiled context from the active universal session is automatically prepared)..."
        bind:value={promptInput}
      ></textarea>
      <button class="btn-primary h-9 px-4" type="submit" disabled={sending || !s.activeSessionId}>
        <Send class="h-3.5 w-3.5" />
        {sending ? "Sending..." : compareMode ? "Compare" : "Send"}
      </button>
    </form>
  </div>
{:else if s.activePage === "timeline"}
  <div class="space-y-3">
    <div class="panel flex items-center justify-between p-3">
      <div>
        <h2 class="font-display text-sm font-semibold">Live Conversation Timeline</h2>
        <p class="text-xs text-zinc-500">Ordered deterministically by (logical_clock, sequence, message_id)</p>
      </div>
      <div class="flex items-center gap-2">
        <select class="input w-44" bind:value={providerFilter}>
          <option value="">All providers</option>
          {#each s.providers as p}
            <option value={p.provider_id}>{p.provider_id}</option>
          {/each}
        </select>
        <button class="btn" onclick={refreshAll}><RefreshCw class="h-3.5 w-3.5" /> Refresh</button>
      </div>
    </div>

    <div class="space-y-2">
      {#each filteredMessages as msg (msg.message_id)}
        <div class="panel p-3 text-xs">
          <div class="mb-1 flex items-center justify-between text-[11px] text-zinc-500">
            <div class="flex items-center gap-2">
              <span class="font-mono">clk:{msg.logical_clock} seq:{msg.sequence}</span>
              <span class="badge bg-violet-500/15 text-violet-400">{msg.provider_id}</span>
              <span class="badge bg-zinc-800 text-zinc-300">{msg.role}</span>
              <span class="font-mono text-[10px]">origin:{msg.origin_id}</span>
            </div>
            <button
              class="btn py-0.5 text-[10px]"
              onclick={() => toggleMessagePrivacy(msg.message_id, msg.excluded_from_sync)}
            >
              {msg.excluded_from_sync ? "Excluded (Click to Share)" : "Shared (Click to Exclude)"}
            </button>
          </div>
          <p class="whitespace-pre-wrap text-zinc-800 dark:text-zinc-200">{msg.plain_text}</p>
        </div>
      {/each}
      {#if filteredMessages.length === 0}
        <div class="panel p-6 text-center text-xs text-zinc-500">No messages match the current filter.</div>
      {/if}
    </div>
  </div>
{:else if s.activePage === "context"}
  <div class="space-y-3">
    <div class="panel p-4">
      <h2 class="font-display text-sm font-semibold">Context Compiler & Handoff Inspector</h2>
      <p class="mb-3 text-xs text-zinc-500">
        Inspect how SessionMesh compiles universal history into provider-compatible context with prompt-injection delimiters, exclusion enforcement, and explicit token estimates.
      </p>
      <div class="grid grid-cols-1 gap-2 md:grid-cols-5">
        <div>
          <label class="mb-1 block text-[11px] text-zinc-500" for="ctx-target">Target Provider</label>
          <select id="ctx-target" class="input" bind:value={targetProvider}>
            {#each s.providers as p}
              <option value={p.provider_id}>{p.provider_id}</option>
            {/each}
          </select>
        </div>
        <div>
          <label class="mb-1 block text-[11px] text-zinc-500" for="ctx-policy">Policy</label>
          <select id="ctx-policy" class="input" bind:value={policy}>
            <option value="full">Full Context</option>
            <option value="incremental">Incremental</option>
            <option value="recent_messages">Recent Messages</option>
            <option value="relevant">Relevant (Keyword)</option>
            <option value="summarized">Summarized (Non-destructive)</option>
            <option value="selective">Selective</option>
          </select>
        </div>
        <div>
          <label class="mb-1 block text-[11px] text-zinc-500" for="ctx-budget">Token Budget (Est.)</label>
          <input id="ctx-budget" type="number" class="input" bind:value={tokenBudget} min="256" max="128000" />
        </div>
        <div>
          <label class="mb-1 block text-[11px] text-zinc-500" for="ctx-query">Relevance Query</label>
          <input id="ctx-query" class="input" placeholder="Optional keywords" bind:value={relevanceQuery} />
        </div>
        <div class="flex items-end gap-2">
          <button class="btn-primary w-full" onclick={runCompile} disabled={compiling || !s.activeSessionId}>
            {compiling ? "Compiling..." : "Compile Preview"}
          </button>
        </div>
      </div>
      {#if handoffMsg}
        <p class="mt-2 text-xs text-emerald-500">{handoffMsg}</p>
      {/if}
    </div>

    {#if s.compiledContext}
      <div class="grid grid-cols-1 gap-3 lg:grid-cols-2">
        <div class="panel p-4 text-xs space-y-2">
          <div class="flex items-center justify-between">
            <h3 class="font-semibold">Compiled Handoff Preview</h3>
            <button class="btn-primary" onclick={authorizeHandoff}>Authorize & Copy Handoff</button>
          </div>
          <div class="flex flex-wrap gap-2 text-[11px] text-zinc-400">
            <span>Est. Tokens: <strong>{s.compiledContext.estimated_tokens}</strong> / {s.compiledContext.token_budget}</span>
            <span>Included: <strong>{s.compiledContext.included_messages.length}</strong></span>
            <span>Excluded: <strong>{s.compiledContext.excluded_message_ids.length}</strong></span>
            <span class="font-mono">rev:{s.compiledContext.revision_hash.slice(0, 12)}</span>
          </div>
          <pre class="max-h-96 overflow-auto rounded border border-zinc-800 bg-zinc-950 p-3 font-mono text-[11px] text-zinc-200 whitespace-pre-wrap">{s.compiledContext.formatted_prompt}</pre>
        </div>

        <div class="panel p-4 text-xs space-y-3">
          <h3 class="font-semibold">Provider API Payload & Exclusions</h3>
          {#if Object.keys(s.compiledContext.exclusion_reasons).length > 0}
            <div class="rounded border border-amber-500/30 bg-amber-500/5 p-2">
              <div class="mb-1 font-semibold text-amber-400">Excluded Messages</div>
              {#each Object.entries(s.compiledContext.exclusion_reasons) as [mid, reason]}
                <div class="font-mono text-[11px]">{mid.slice(0, 8)}... → {reason}</div>
              {/each}
            </div>
          {/if}
          <pre class="max-h-80 overflow-auto rounded border border-zinc-800 bg-zinc-950 p-3 font-mono text-[11px] text-zinc-300">{JSON.stringify(s.compiledContext.provider_payload, null, 2)}</pre>
        </div>
      </div>
    {/if}

    <div class="panel p-4 text-xs">
      <h3 class="mb-2 font-semibold">Recorded Handoff Transfers</h3>
      <div class="overflow-x-auto">
        <table class="w-full text-left">
          <thead class="border-b border-zinc-800 text-[11px] text-zinc-500">
            <tr>
              <th class="py-1.5">From → To</th>
              <th class="py-1.5">Mode</th>
              <th class="py-1.5">Status</th>
              <th class="py-1.5">Authorized</th>
              <th class="py-1.5">Time</th>
            </tr>
          </thead>
          <tbody>
            {#each s.transfers as t}
              <tr class="border-b border-zinc-800/50">
                <td class="py-1.5 font-mono">{t.source_provider} → {t.destination_provider}</td>
                <td class="py-1.5">{t.mode}</td>
                <td class="py-1.5"><span class="badge bg-zinc-800">{t.status}</span></td>
                <td class="py-1.5">{t.authorized_by_user ? "Yes" : "No"}</td>
                <td class="py-1.5 font-mono text-[11px] text-zinc-500">{t.created_at}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  </div>
{/if}
